use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use tokio::sync::Mutex;

use crate::log_err;
use crate::log_info;
use crate::modrinth::client;
use crate::modrinth::structs::{ManifestEntry, ModrinthManifest};
use crate::utils::backup_corrupt_file;
use crate::utils::download_file::{file_sha1, write_atomic};
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::{is_not_found_error, list_dir_entries};

use super::apply::InstallContext;
use super::resolve::fetch_project_display_info;

pub(super) static MANIFEST_WRITE_LOCK: Mutex<()> = Mutex::const_new(());

pub async fn load_manifest(path: &Path) -> Result<ModrinthManifest> {
    let content = match tokio::fs::read_to_string(path).await {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ModrinthManifest::default())
        }
        Err(e) => {
            return Err(e).with_context(|| format!("Не удалось прочитать манифест модов {path:?}"))
        }
    };
    match serde_json::from_str(&content) {
        Ok(manifest) => Ok(manifest),
        Err(e) => {
            let error =
                anyhow::Error::new(e).context(format!("Некорректный манифест модов {path:?}"));
            backup_corrupt_file(path, "json.bak", &error)?;
            Ok(ModrinthManifest::default())
        }
    }
}

pub async fn save_manifest(path: &Path, manifest: &ModrinthManifest) -> Result<()> {
    let content = serde_json::to_vec_pretty(manifest).map_err(|e| {
        LauncherError::Modrinth(format!("Не удалось сериализовать манифест модов: {e:#}"))
    })?;
    write_atomic(path, &content).await.map_err(|e| {
        LauncherError::Modrinth(format!(
            "Не удалось сохранить манифест модов {path:?}: {e:#}"
        ))
        .into()
    })
}

pub(super) async fn update_manifest<R>(
    ctx: &InstallContext,
    update: impl AsyncFnOnce(&mut ModrinthManifest) -> Result<R>,
) -> Result<R> {
    let _write_guard = MANIFEST_WRITE_LOCK.lock().await;
    let mut manifest = load_manifest(&ctx.manifest_path).await?;
    update(&mut manifest).await
}

pub(super) async fn collect_installed_hashes(mods_dir: &Path) -> Result<HashMap<String, String>> {
    let mut local_hashes: HashMap<String, String> = HashMap::new();

    let entries = match list_dir_entries(mods_dir).await {
        Ok(entries) => entries,
        Err(e) if is_not_found_error(&e) => return Ok(local_hashes),
        Err(e) => {
            return Err(e).with_context(|| format!("Не удалось прочитать папку модов {mods_dir:?}"))
        }
    };

    for entry in entries {
        if !entry
            .file_type()
            .await
            .map(|t| t.is_file())
            .unwrap_or(false)
        {
            continue;
        }
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "part") {
            continue;
        }
        let filename = entry.file_name().to_string_lossy().to_string();
        match file_sha1(&path).await {
            Ok(hash) => {
                local_hashes.insert(filename, hash);
            }
            Err(e) => {
                log_err!("[modrinth] Не удалось вычислить хеш {:?}: {}", path, e);
            }
        }
    }

    Ok(local_hashes)
}

pub async fn sync_installed_from_scan(ctx: &InstallContext) -> Result<ModrinthManifest> {
    sync_installed_from_scan_full(ctx)
        .await
        .map(|(manifest, _)| manifest)
}

pub async fn sync_installed_from_scan_full(
    ctx: &InstallContext,
) -> Result<(ModrinthManifest, HashMap<String, String>)> {
    update_manifest(ctx, async |manifest| {
        let local_hashes = collect_installed_hashes(&ctx.mods_dir).await?;
        sync_locked(ctx, manifest, local_hashes).await
    })
    .await
}

#[cfg(test)]
pub async fn sync_installed_from_hashes(
    ctx: &InstallContext,
    local_hashes: HashMap<String, String>,
) -> Result<ModrinthManifest> {
    update_manifest(ctx, async |manifest| {
        sync_locked(ctx, manifest, local_hashes).await
    })
    .await
    .map(|(manifest, _)| manifest)
}

pub(super) async fn sync_locked(
    ctx: &InstallContext,
    manifest: &mut ModrinthManifest,
    local_hashes: HashMap<String, String>,
) -> Result<(ModrinthManifest, HashMap<String, String>)> {
    let mut changed = false;

    manifest.mods.retain(|_, entry| {
        let present = local_hashes.values().any(|h| *h == entry.sha1);
        if !present {
            if local_hashes.contains_key(&entry.filename) {
                log_err!(
                    "[modrinth] Содержимое файла {} отличается от манифеста ({}), запись удаляется",
                    entry.filename,
                    entry.version_number
                );
            } else {
                log_info!(
                    "[modrinth] Файл манифеста отсутствует в mods: {} ({})",
                    entry.filename,
                    entry.version_number
                );
            }
            changed = true;
        }
        present
    });

    let foreign_hashes: Vec<String> = local_hashes
        .values()
        .filter(|h| !manifest.mods.values().any(|e| &e.sha1 == *h))
        .filter(|h| !manifest.known_hashes.iter().any(|known| known == *h))
        .cloned()
        .collect();

    if !foreign_hashes.is_empty() {
        match client::get_versions_from_hashes(&foreign_hashes, &ctx.loaders, &ctx.game_versions)
            .await
        {
            Ok(found) => {
                let missing_projects: Vec<String> = found
                    .values()
                    .map(|v| v.project_id.clone())
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .filter(|id| !manifest.mods.contains_key(id))
                    .collect();
                let projects = fetch_project_display_info(&missing_projects).await;
                let hash_to_filename: HashMap<&str, &str> = local_hashes
                    .iter()
                    .map(|(filename, hash)| (hash.as_str(), filename.as_str()))
                    .collect();

                for (hash, version) in &found {
                    let Some(filename) = hash_to_filename.get(hash.as_str()) else {
                        continue;
                    };
                    let project_id = version.project_id.clone();
                    if manifest.mods.contains_key(&project_id) {
                        if !manifest.known_hashes.iter().any(|known| known == hash) {
                            manifest.known_hashes.push(hash.clone());
                            changed = true;
                        }
                        continue;
                    }
                    let (title, icon_url, _) = projects
                        .get(&project_id)
                        .cloned()
                        .unwrap_or_else(|| (version.name.clone(), None, None));
                    log_info!(
                        "[modrinth] Обнаружен мод Modrinth по хешу: {} ({})",
                        filename,
                        version.version_number
                    );
                    changed = true;
                    manifest.mods.insert(
                        project_id.clone(),
                        ManifestEntry {
                            project_id,
                            slug: None,
                            title,
                            icon_url,
                            filename: (*filename).to_string(),
                            sha1: hash.clone(),
                            version_id: version.id.clone(),
                            version_number: version.version_number.clone(),
                        },
                    );
                }
            }
            Err(e) => {
                log_err!("[modrinth] Не удалось определить моды по хешам: {}", e);
            }
        }
    }

    let known_before = manifest.known_hashes.len();
    manifest
        .known_hashes
        .retain(|known| local_hashes.values().any(|h| h == known));
    if manifest.known_hashes.len() != known_before {
        changed = true;
    }

    if changed {
        save_manifest(&ctx.manifest_path, manifest).await?;
    }
    Ok((std::mem::take(manifest), local_hashes))
}

#[cfg(test)]
mod tests;
