use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, bail, Result};

use crate::log_err;
use crate::log_info;
use crate::modrinth::structs::{ManifestEntry, ModrinthVersion};
use crate::utils::download_file::{download_and_verify_with, download_file_limited, sha1_matches};
use crate::utils::env_info::{ensure_https_url, is_safe_relative_path};
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::{remove_file_best_effort, remove_file_if_exists};
use crate::utils::semaphore::{semaphore_core, SemaphoreInfo};

use super::cleanup::remove_mod_file_if_untracked;
use super::manifest::{load_manifest, save_manifest, MANIFEST_WRITE_LOCK};
use super::resolve::{fetch_project_display_info, primary_file, resolve_project};

static INSTALL_SEQ: AtomicU64 = AtomicU64::new(0);

const MAX_MOD_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

pub(super) fn mod_download_limit(declared: u64) -> u64 {
    if declared == 0 {
        MAX_MOD_DOWNLOAD_BYTES
    } else {
        declared.min(MAX_MOD_DOWNLOAD_BYTES)
    }
}

pub(super) fn ensure_safe_mod_url(url: &str) -> Result<()> {
    let parsed = reqwest::Url::parse(url).map_err(|e| {
        LauncherError::Modrinth(format!("Некорректный URL файла мода {url:?}: {e}"))
    })?;
    if !parsed.username().is_empty() {
        bail!("URL файла мода не должен содержать учётные данные: {url}");
    }
    let loopback = parsed
        .host_str()
        .is_some_and(|host| matches!(host, "127.0.0.1" | "::1" | "localhost"));
    if cfg!(test) && loopback {
        return Ok(());
    }
    ensure_https_url(
        url,
        |url, error| {
            LauncherError::Modrinth(format!("Некорректный URL файла мода {url:?}: {error}")).into()
        },
        |url| anyhow!("URL файла мода должен использовать https: {url}"),
    )
}

pub struct InstallContext {
    pub loaders: Vec<String>,
    pub game_versions: Vec<String>,
    pub mods_dir: PathBuf,
    pub manifest_path: PathBuf,
}

#[derive(Debug)]
pub struct InstallReport {
    pub installed: Vec<String>,
    pub skipped: Vec<String>,
    pub resolved: Vec<String>,
}

#[derive(Debug, Default)]
pub struct ModCleanupReport {
    pub removed: Vec<String>,
    pub failed: Vec<(String, String)>,
}

pub async fn install_project(
    ctx: &InstallContext,
    project_id: &str,
    version_id: Option<&str>,
) -> Result<InstallReport> {
    let mut visited: HashSet<String> = HashSet::new();
    let mut resolved: Vec<ModrinthVersion> = Vec::new();

    log_info!(
        "[modrinth] Установка мода {}: version_id={:?}, loaders={:?}, game_versions={:?}",
        project_id,
        version_id,
        ctx.loaders,
        ctx.game_versions
    );
    let installed_manifest = load_manifest(&ctx.manifest_path).await?;
    resolve_project(
        ctx,
        project_id,
        version_id,
        &mut visited,
        &mut resolved,
        &installed_manifest,
    )
    .await?;

    tokio::fs::create_dir_all(&ctx.mods_dir)
        .await
        .map_err(|e| {
            LauncherError::Modrinth(format!(
                "Не удалось создать директорию модов {:?}: {e:#}",
                ctx.mods_dir
            ))
        })?;

    let mut report = InstallReport {
        installed: Vec::new(),
        skipped: Vec::new(),
        resolved: resolved
            .iter()
            .map(|version| version.project_id.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect(),
    };
    report.resolved.sort();
    let mut installed_entries: Vec<ManifestEntry> = Vec::new();
    let mut pending: Vec<PendingModFile> = Vec::new();

    let project_ids: Vec<String> = resolved
        .iter()
        .map(|version| version.project_id.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let display_info = fetch_project_display_info(&project_ids).await;

    for version in &resolved {
        let file = primary_file(version)?;
        let sha1 = file.hashes.get("sha1").cloned().ok_or_else(|| {
            LauncherError::Modrinth(format!(
                "Файл версии {} без SHA1-хеша",
                version.version_number
            ))
        })?;

        if !is_safe_relative_path(&file.filename) {
            return Err(LauncherError::InvalidModFilename(file.filename.clone()).into());
        }

        let (title, icon_url, slug) = display_info
            .get(&version.project_id)
            .cloned()
            .unwrap_or_else(|| (version.name.clone(), None, None));

        let entry = ManifestEntry {
            project_id: version.project_id.clone(),
            slug,
            title,
            icon_url,
            filename: file.filename.clone(),
            sha1,
            version_id: version.id.clone(),
            version_number: version.version_number.clone(),
        };
        let dest = ctx.mods_dir.join(&entry.filename);

        if sha1_matches(&dest, &entry.sha1).await {
            log_info!(
                "[modrinth] Уже установлен: {} ({})",
                entry.filename,
                entry.version_number
            );
            report.skipped.push(entry.filename.clone());
        } else {
            ensure_safe_mod_url(&file.url)?;
            pending.push(PendingModFile {
                entry: entry.clone(),
                url: file.url.clone(),
                max_bytes: mod_download_limit(file.size),
            });
        }
        installed_entries.push(entry);
    }

    let install_seq = INSTALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let staged = download_mod_files(ctx, &pending, install_seq).await?;

    if let Err(error) = commit_install(ctx, &installed_entries, &staged).await {
        remove_staged_files(&staged).await;
        return Err(error);
    }

    for file in &staged {
        log_info!(
            "[modrinth] Установлен: {} ({})",
            file.entry.filename,
            file.entry.version_number
        );
        report.installed.push(file.entry.filename.clone());
    }
    Ok(report)
}

pub(super) struct StagedModFile {
    entry: ManifestEntry,
    staged: PathBuf,
}

struct AppliedModFile {
    dest: PathBuf,
    backup: Option<PathBuf>,
}

pub(super) async fn commit_install(
    ctx: &InstallContext,
    entries: &[ManifestEntry],
    staged: &[StagedModFile],
) -> Result<()> {
    let _write_guard = MANIFEST_WRITE_LOCK.lock().await;
    let mut manifest = load_manifest(&ctx.manifest_path).await?;

    let mut displaced: Vec<String> = Vec::new();
    for entry in entries {
        if let Some(previous) = manifest.mods.get(&entry.project_id) {
            if previous.filename != entry.filename {
                displaced.push(previous.filename.clone());
            }
        }
    }
    displaced.sort();
    displaced.dedup();

    for entry in entries {
        manifest
            .mods
            .insert(entry.project_id.clone(), entry.clone());
    }

    let applied = apply_staged_files(ctx, staged).await?;

    if let Err(error) = save_manifest(&ctx.manifest_path, &manifest).await {
        log_info!(
            "[modrinth] Сбой сохранения манифеста: перенесённые файлы возвращаются к состоянию до установки"
        );
        rollback_applied_files(&applied).await;
        return Err(error);
    }

    for filename in &displaced {
        remove_mod_file_if_untracked(&ctx.mods_dir, &manifest, filename).await;
    }
    remove_backups(&applied).await;
    Ok(())
}

async fn apply_staged_files(
    ctx: &InstallContext,
    staged: &[StagedModFile],
) -> Result<Vec<AppliedModFile>> {
    let mut applied: Vec<AppliedModFile> = Vec::with_capacity(staged.len());
    for file in staged {
        let dest = ctx.mods_dir.join(&file.entry.filename);
        let backup = match backup_existing_file(&dest, &file.staged).await {
            Ok(backup) => backup,
            Err(error) => {
                rollback_applied_files(&applied).await;
                return Err(error);
            }
        };
        if let Err(e) = tokio::fs::rename(&file.staged, &dest).await {
            log_info!(
                "[modrinth] Ошибка переноса файла {:?}: установка откатывается к состоянию до установки",
                file.entry.filename
            );
            if let Some(backup) = &backup {
                restore_backup(backup, &dest).await;
            }
            rollback_applied_files(&applied).await;
            return Err(LauncherError::Modrinth(format!(
                "Не удалось переместить скачанный мод {:?} в {dest:?}: {e:#}",
                file.staged
            ))
            .into());
        }
        applied.push(AppliedModFile { dest, backup });
    }
    Ok(applied)
}

async fn backup_existing_file(dest: &Path, staged: &Path) -> Result<Option<PathBuf>> {
    let metadata = match tokio::fs::symlink_metadata(dest).await {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(LauncherError::Modrinth(format!(
                "Не удалось проверить существующий файл мода {dest:?}: {e:#}"
            ))
            .into())
        }
    };
    if metadata.is_dir() {
        return Ok(None);
    }
    let backup = staged.with_extension("backup.part");
    tokio::fs::rename(dest, &backup).await.map_err(|e| {
        LauncherError::Modrinth(format!(
            "Не удалось сохранить прежний файл мода {dest:?}: {e:#}"
        ))
    })?;
    Ok(Some(backup))
}

async fn rollback_applied_files(applied: &[AppliedModFile]) {
    for file in applied.iter().rev() {
        if let Err(e) = remove_file_if_exists(&file.dest).await {
            log_err!(
                "[modrinth] Не удалось убрать новый файл мода {:?} при откате: {e}",
                file.dest
            );
        }
        if let Some(backup) = &file.backup {
            restore_backup(backup, &file.dest).await;
        }
    }
}

async fn restore_backup(backup: &Path, dest: &Path) {
    if let Err(e) = tokio::fs::rename(backup, dest).await {
        log_err!(
            "[modrinth] Не удалось вернуть прежний файл мода {dest:?} из {:?}: {e}",
            backup
        );
    }
}

async fn remove_backups(applied: &[AppliedModFile]) {
    for file in applied {
        let Some(backup) = &file.backup else {
            continue;
        };
        remove_file_best_effort(
            backup,
            "[modrinth] Не удалось удалить резервную копию файла мода",
        )
        .await;
    }
}

pub(super) struct PendingModFile {
    entry: ManifestEntry,
    url: String,
    max_bytes: u64,
}

pub(super) async fn download_mod_files(
    ctx: &InstallContext,
    pending: &[PendingModFile],
    install_seq: u64,
) -> Result<Vec<StagedModFile>> {
    if pending.is_empty() {
        return Ok(Vec::new());
    }

    let staged: Vec<StagedModFile> = pending
        .iter()
        .enumerate()
        .map(|(index, file)| StagedModFile {
            entry: file.entry.clone(),
            staged: ctx.mods_dir.join(staged_mod_filename(
                &file.entry.filename,
                install_seq,
                index,
            )),
        })
        .collect();

    let mut file_data: HashMap<PathBuf, (String, u64)> = HashMap::new();
    let mut list: Vec<SemaphoreInfo> = Vec::new();
    for (file, staged_file) in pending.iter().zip(&staged) {
        file_data.insert(
            staged_file.staged.clone(),
            (file.entry.sha1.clone(), file.max_bytes),
        );
        list.push(SemaphoreInfo {
            url: file.url.clone(),
            dest: staged_file
                .staged
                .file_name()
                .map(PathBuf::from)
                .ok_or_else(|| {
                    LauncherError::Modrinth(format!(
                        "Некорректное staging-имя для файла мода {}",
                        file.entry.filename
                    ))
                })?,
        });
    }
    let file_data = Arc::new(file_data);

    let futures = semaphore_core(
        ctx.mods_dir.clone(),
        list,
        move |url, dest| {
            let file_data = Arc::clone(&file_data);
            async move {
                let (expected, max_bytes) = file_data.get(&dest).cloned().ok_or_else(|| {
                    LauncherError::Modrinth(format!("Нет данных проверки для файла мода {dest:?}"))
                })?;
                download_and_verify_with(
                    &dest,
                    Some(expected.as_str()),
                    false,
                    move |path| async move {
                        download_file_limited(&url, &path, Some(max_bytes)).await
                    },
                )
                .await
                .map(|_| ())
            }
        },
        None::<fn(&str)>,
    );
    let results = futures::future::join_all(futures).await;

    let mut first_error: Option<anyhow::Error> = None;
    for (file, result) in pending.iter().zip(results) {
        if let Err(e) = result {
            log_err!(
                "[modrinth] Файл мода {} не скачан: {:?}",
                file.entry.filename,
                e
            );
            if first_error.is_none() {
                first_error = Some(e);
            }
        }
    }

    if let Some(error) = first_error {
        remove_staged_files(&staged).await;
        return Err(error);
    }
    Ok(staged)
}

pub(super) fn staged_mod_filename(filename: &str, install_seq: u64, index: usize) -> String {
    format!(
        "{filename}.{}.{}.{}.part",
        std::process::id(),
        install_seq,
        index
    )
}

pub(super) async fn remove_staged_files(staged: &[StagedModFile]) {
    for file in staged {
        remove_file_best_effort(
            &file.staged,
            "[modrinth] Не удалось удалить временный файл мода",
        )
        .await;
    }
}

#[cfg(test)]
mod tests;
