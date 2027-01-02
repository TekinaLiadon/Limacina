use std::collections::HashSet;
use std::path::Path;

use anyhow::{Context, Result};

use crate::log_err;
use crate::log_info;
use crate::modrinth::client;
use crate::modrinth::structs::{ManifestEntry, ModrinthManifest};
use crate::utils::env_info::is_safe_relative_path;
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::{is_not_found_error, list_dir_entries, remove_file_if_exists};

use super::apply::{InstallContext, ModCleanupReport};
use super::manifest::{load_manifest, save_manifest, update_manifest, MANIFEST_WRITE_LOCK};

pub(super) async fn remove_mod_file_if_untracked(
    mods_dir: &Path,
    manifest: &ModrinthManifest,
    filename: &str,
) {
    if manifest
        .mods
        .values()
        .any(|entry| entry.filename == filename)
    {
        log_info!(
            "[modrinth] Файл {} остаётся: он используется другим модулем",
            filename
        );
        return;
    }
    if !is_safe_relative_path(filename) {
        log_err!(
            "[modrinth] Имя удаляемого файла мода небезопасно, удаление пропущено: {}",
            filename
        );
        return;
    }

    let dest = mods_dir.join(filename);
    if !dest.exists() {
        return;
    }
    match tokio::fs::remove_file(&dest).await {
        Ok(()) => log_info!("[modrinth] Удалён файл мода: {}", filename),
        Err(e) => log_err!("[modrinth] Не удалось удалить файл мода {dest:?}: {e}"),
    }
}

pub async fn uninstall_project(ctx: &InstallContext, project_id: &str) -> Result<()> {
    update_manifest(ctx, async |manifest| {
        let entry = manifest.mods.remove(project_id).ok_or_else(|| {
            LauncherError::Modrinth(format!("Мод {project_id} не установлен через Modrinth"))
        })?;

        if !is_safe_relative_path(&entry.filename) {
            return Err(LauncherError::InvalidModFilename(entry.filename.clone()).into());
        }

        save_manifest(&ctx.manifest_path, manifest).await?;
        remove_mod_file_if_untracked(&ctx.mods_dir, manifest, &entry.filename).await;
        log_info!(
            "[modrinth] Удалён мод: {} ({})",
            entry.title,
            entry.version_number
        );
        Ok(())
    })
    .await
}

pub async fn cleanup_mods_outside_set(
    ctx: &InstallContext,
    keep_project_ids: &HashSet<String>,
) -> Result<ModCleanupReport> {
    let _write_guard = MANIFEST_WRITE_LOCK.lock().await;
    let mut manifest = load_manifest(&ctx.manifest_path).await?;

    let keep_filenames: HashSet<String> = manifest
        .mods
        .values()
        .filter(|entry| keep_project_ids.contains(&entry.project_id))
        .map(|entry| entry.filename.clone())
        .collect();

    if keep_filenames.is_empty() {
        log_info!(
            "[modrinth] В наборе нет установленных модов — очистка папки модов пропущена, локальные моды не тронуты"
        );
        return Ok(ModCleanupReport::default());
    }

    let mut report = ModCleanupReport::default();
    let entries = match list_dir_entries(&ctx.mods_dir).await {
        Ok(entries) => entries,
        Err(e) if is_not_found_error(&e) => return Ok(report),
        Err(e) => {
            return Err(e)
                .with_context(|| format!("Не удалось прочитать папку модов {:?}", ctx.mods_dir))
        }
    };

    for entry in entries {
        let is_file = entry
            .file_type()
            .await
            .map(|kind| kind.is_file())
            .unwrap_or(false);
        if !is_file {
            continue;
        }
        let filename = entry.file_name().to_string_lossy().to_string();
        if keep_filenames.contains(&filename) {
            continue;
        }
        if !filename.to_lowercase().ends_with(".jar") {
            continue;
        }

        log_info!("[modrinth] Удаление мода вне набора: {}", filename);
        match remove_file_if_exists(&entry.path()).await {
            Ok(()) => report.removed.push(filename),
            Err(e) => {
                log_err!(
                    "[modrinth] Не удалось удалить мод вне набора {}: {e}",
                    filename
                );
                report.failed.push((filename, format!("{e}")));
            }
        }
    }

    report.removed.sort();
    if report.removed.is_empty() {
        return Ok(report);
    }

    let removed: HashSet<String> = report.removed.iter().cloned().collect();
    manifest
        .mods
        .retain(|_, entry| !removed.contains(&entry.filename));
    save_manifest(&ctx.manifest_path, &manifest).await?;
    log_info!(
        "[modrinth] Очистка набора удалила файлов: {}",
        report.removed.len()
    );
    Ok(report)
}

#[derive(Debug)]
pub struct UpdateCheck {
    pub project_id: String,
    pub current_version: String,
    pub available_version: Option<String>,
}

pub async fn check_updates(ctx: &InstallContext) -> Result<Vec<UpdateCheck>> {
    let manifest = load_manifest(&ctx.manifest_path).await?;
    if manifest.mods.is_empty() {
        return Ok(Vec::new());
    }

    let entries: Vec<&ManifestEntry> = manifest.mods.values().collect();
    let hashes: Vec<String> = entries.iter().map(|entry| entry.sha1.clone()).collect();
    let latest = client::get_version_updates_from_hashes(&hashes, &ctx.loaders, &ctx.game_versions)
        .await
        .map_err(|e| {
            LauncherError::Modrinth(format!("Не удалось проверить обновления модов: {e:#}"))
        })?;

    let mut result = Vec::new();
    for entry in entries {
        let Some(version) = latest.get(&entry.sha1) else {
            log_info!(
                "[modrinth] Файл {} не распознан Modrinth, обновления для него недоступны",
                entry.filename
            );
            result.push(UpdateCheck {
                project_id: entry.project_id.clone(),
                current_version: entry.version_number.clone(),
                available_version: None,
            });
            continue;
        };
        let available = (version.id != entry.version_id && version.version_type == "release")
            .then(|| version.version_number.clone());
        result.push(UpdateCheck {
            project_id: entry.project_id.clone(),
            current_version: entry.version_number.clone(),
            available_version: available,
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
