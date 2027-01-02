use crate::log_err;
use crate::log_info;
use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
use crate::step_try;
use crate::utils::env_info::{is_safe_relative_path, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::{list_dir_entries_recursive, remove_file_if_exists};
use crate::utils::step_events::StepHandle;
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use tokio::sync::Mutex;

use super::files::{sync_folder_set, FilesSyncReport, FolderSync, SYNC_SOURCE};
use super::list::fetch_sync_files_list;
use super::sync_optional_mods;

const SYNC_CLEAN_STEP_ID: &str = "sync.clean";
const SYNC_CLEAN_STEP_LABEL: &str = "Очистка лишних файлов";

pub async fn download_sync_files(
    project_name: String,
    state: &Mutex<GlobalState>,
) -> Result<FilesSyncReport> {
    let config = state.lock().await.project_config.clone();
    let folders = config.normalized_sync_folders();
    let result: Result<FilesSyncReport> = async {
        let Some(sync) = sync_folder_set(
            &project_name,
            state,
            &SYNC_SOURCE,
            &folders,
            "[sync] Список syncFolders пуст — синхронизация папок пропущена",
            "Не удалось синхронизировать обязательные папки",
            |client, server_url, project_name| {
                Box::pin(fetch_sync_files_list(client, server_url, project_name))
            },
        )
        .await?
        else {
            return Ok(FilesSyncReport::default());
        };
        let FolderSync { ctx, list, report } = sync;
        let core = launcher_path(Some(&project_name))?;
        let sync_files = list.clone().unwrap_or_default();
        let mods_dir = core.join("mods");
        let cache_dir = core.join("optional-mods-cache");
        let mandatory_mods = mandatory_mod_names(&sync_files);
        let optional_protected = match sync_profile_optional_mods(
            &ctx,
            &config,
            &mods_dir,
            &cache_dir,
            &mandatory_mods,
        )
        .await
        {
            Ok(protected) => protected,
            Err(e) if LauncherError::is_cancelled_error(&e) => return Err(e),
            Err(e) => {
                log_err!(
                    "[optional-mods] Синк необязательных модов не удался, запуск продолжается: {e:#}"
                );
                HashSet::new()
            }
        };

        let clean_step = StepHandle::start(SYNC_CLEAN_STEP_ID, SYNC_CLEAN_STEP_LABEL);
        let clean_list = list
            .as_ref()
            .filter(|list| !list.is_empty() && !folders.is_empty());
        match clean_list {
            Some(list) => {
                step_try!(
                    clean_step,
                    cleanup_extra_sync_files(&core, &folders, list, &optional_protected).await
                );
                clean_step.finish(false);
            }
            None => {
                log_info!("[sync] Очистка лишних файлов пропущена: нет списка или папок синхронизации");
                clean_step.finish(true);
            }
        }

        Ok(report)
    }
    .await;

    LauncherError::classify(result, LauncherError::LauncherServer)
}

async fn sync_profile_optional_mods(
    ctx: &super::auth::ApiContext,
    config: &ProjectConfig,
    mods_dir: &Path,
    cache_dir: &Path,
    mandatory_mods: &HashSet<String>,
) -> Result<HashSet<String>> {
    if config.mod_loader == ModLoader::Vanilla {
        return Ok(HashSet::new());
    }
    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }
    sync_optional_mods(ctx, config, mods_dir, cache_dir, mandatory_mods).await
}

fn mandatory_mod_names(files: &HashMap<String, String>) -> HashSet<String> {
    files
        .keys()
        .filter_map(|key| key.strip_prefix("mods/"))
        .map(str::to_string)
        .collect()
}

fn slash_path(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

async fn cleanup_extra_sync_files(
    core: &Path,
    folders: &[String],
    file_list: &HashMap<String, String>,
    protected: &HashSet<String>,
) -> Result<()> {
    let expected: HashSet<String> = file_list
        .keys()
        .filter(|key| is_safe_relative_path(key))
        .map(|key| key.replace('\\', "/"))
        .collect();

    for folder in folders {
        let folder_path = core.join(folder);
        remove_extra_in_folder(core, &folder_path, &expected, protected).await?;
    }
    Ok(())
}

fn walk_error_message(error: &anyhow::Error) -> String {
    if error.chain().count() > 1 {
        format!("Не удалось открыть папку синхронизации {error:#}")
    } else {
        format!("Не удалось прочитать запись в папке синхронизации: {error}")
    }
}

async fn remove_extra_in_folder(
    core: &Path,
    folder_path: &Path,
    expected: &HashSet<String>,
    protected: &HashSet<String>,
) -> Result<()> {
    let entries = match list_dir_entries_recursive(folder_path).await {
        Ok(entries) => entries,
        Err(e) => {
            let message = walk_error_message(&e);
            log_err!("[sync] {message}");
            return Err(LauncherError::DiskIo(message).into());
        }
    };
    for entry in entries {
        let file_type = entry.file_type().await.map_err(|e| {
            log_err!(
                "[sync] Не удалось определить тип записи {:?}: {}",
                entry.path(),
                e
            );
            LauncherError::DiskIo(format!("Не удалось определить тип записи: {e}"))
        })?;
        if !file_type.is_file() {
            continue;
        }
        let path = entry.path();
        let Ok(relative_path) = path.strip_prefix(core) else {
            continue;
        };
        let relative = slash_path(relative_path);
        if expected.contains(&relative) {
            continue;
        }
        if is_protected_optional(&relative, protected) {
            log_info!(
                "[sync] Файл защищён от очистки (включённый необязательный мод): {}",
                relative
            );
            continue;
        }
        log_info!("[sync] Удаление лишнего файла: {}", relative);
        remove_file_if_exists(&path).await.map_err(|e| {
            log_err!("[sync] Не удалось удалить лишний файл {}: {}", relative, e);
            LauncherError::DiskIo(format!("Не удалось удалить лишний файл {relative}: {e}"))
        })?;
    }
    Ok(())
}

fn is_protected_optional(relative: &str, protected: &HashSet<String>) -> bool {
    relative
        .strip_prefix("mods/")
        .is_some_and(|name| protected.contains(name))
}

#[cfg(test)]
mod tests;
