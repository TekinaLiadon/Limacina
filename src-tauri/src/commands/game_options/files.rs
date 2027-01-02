use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tokio::fs;

use super::format::{uses_normalized_fov, OPTIONS_RESOURCE_PACK_PREFIX};
use super::{
    merge_options, parse_options, parse_options_version, GameOptions, GameOptionsData,
    GLOBAL_OPTIONS_FILE, OPTIONS_FILE, PENDING_OPTIONS_FILE, SETTINGS_DIR_NAME,
};
use crate::log_err;
use crate::log_info;
use crate::state::config::{ensure_project_selected, load_config_or_default};
use crate::utils::download_file::{read_to_string_opt, write_atomic};
use crate::utils::env_info::{ensure_safe_project_name, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::{
    ensure_parent_dir_with, is_not_found_error, list_dir_entries, remove_file_if_exists,
};

pub(super) fn options_file_path(project_name: &str) -> Result<PathBuf> {
    ensure_safe_project_name(project_name)?;
    Ok(launcher_path(Some(project_name))?.join(OPTIONS_FILE))
}

pub(super) fn global_options_file_path() -> Result<PathBuf> {
    Ok(launcher_path(None)?
        .join(SETTINGS_DIR_NAME)
        .join(GLOBAL_OPTIONS_FILE))
}

pub(super) fn pending_options_path(project_name: &str) -> Result<PathBuf> {
    ensure_safe_project_name(project_name)?;
    Ok(launcher_path(Some(project_name))?.join(PENDING_OPTIONS_FILE))
}

pub(super) async fn read_pending_options(project_name: &str) -> Result<Option<GameOptions>> {
    let path = pending_options_path(project_name)?;
    let Some(content) = read_to_string_opt(&path).await? else {
        return Ok(None);
    };
    match serde_json::from_str::<GameOptions>(&content) {
        Ok(options) => Ok(Some(options)),
        Err(e) => {
            log_err!("[game-options] Повреждён файл отложенных настроек игры {path:?}: {e}");
            Ok(None)
        }
    }
}

pub(super) async fn write_pending_options(project_name: &str, options: &GameOptions) -> Result<()> {
    let path = pending_options_path(project_name)?;
    let content = serde_json::to_string_pretty(options)
        .context("Не удалось сериализовать отложенные настройки игры")?;
    write_options_file(&path, &content).await
}

pub(super) async fn clear_pending_options(project_name: &str) -> Result<()> {
    let path = pending_options_path(project_name)?;
    remove_file_if_exists(&path)
        .await
        .with_context(|| format!("Не удалось удалить отложенные настройки игры {path:?}"))
}

pub async fn install_options_for_project(
    project_name: &str,
    options: Option<&GameOptions>,
) -> Result<Option<GameOptions>> {
    if options.is_some() {
        return Ok(options.cloned());
    }
    read_pending_options(project_name).await
}

pub async fn clear_pending_after_install(project_name: &str, game_dir: &Path) -> Result<()> {
    let ready = read_to_string_opt(&game_dir.join(OPTIONS_FILE))
        .await?
        .is_some_and(|content| parse_options_version(&content).is_some());
    if ready {
        clear_pending_options(project_name).await?;
    }
    Ok(())
}

pub(super) async fn list_resource_packs(project_name: &str) -> Result<Vec<String>> {
    ensure_safe_project_name(project_name)?;
    let dir = launcher_path(Some(project_name))?.join("resourcepacks");
    let mut packs = Vec::new();
    let entries = match list_dir_entries(&dir).await {
        Ok(entries) => entries,
        Err(e) if is_not_found_error(&e) => return Ok(packs),
        Err(e) => {
            return LauncherError::classify(
                Err(e).with_context(|| format!("Не удалось прочитать {:?}", dir)),
                LauncherError::DiskIo,
            );
        }
    };
    for entry in entries {
        let path = entry.path();
        let is_pack = match fs::metadata(&path).await {
            Ok(metadata) if metadata.is_file() => true,
            Ok(metadata) if metadata.is_dir() => fs::metadata(path.join("pack.mcmeta"))
                .await
                .map(|meta| meta.is_file())
                .unwrap_or(false),
            _ => false,
        };
        if is_pack {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                packs.push(format!("{OPTIONS_RESOURCE_PACK_PREFIX}{name}"));
            }
        }
    }
    packs.sort();
    Ok(packs)
}
pub(super) fn normalize_resource_packs(resource_packs: &mut [String], available_packs: &[String]) {
    for pack in resource_packs.iter_mut() {
        if pack.contains('/') {
            continue;
        }
        let entry = format!("{OPTIONS_RESOURCE_PACK_PREFIX}{pack}");
        if available_packs.iter().any(|available| available == &entry) {
            *pack = entry;
        }
    }
}

pub(super) async fn global_options_content() -> Result<Option<String>> {
    let path = global_options_file_path()?;
    read_to_string_opt(&path).await
}

pub(super) async fn resolve_mc_version(project_name: &str) -> String {
    load_config_or_default(project_name)
        .await
        .map(|config| config.mc_version)
        .unwrap_or_default()
}

pub(super) async fn options_file_state(
    project_name: &str,
) -> Result<(PathBuf, Option<String>, bool)> {
    ensure_project_selected(project_name)?;
    let path = options_file_path(project_name)?;
    let content = read_to_string_opt(&path).await?;
    let version_ready = content
        .as_deref()
        .is_some_and(|content| parse_options_version(content).is_some());
    Ok((path, content, version_ready))
}
pub(super) async fn get_game_options_inner(project_name: &str) -> Result<GameOptionsData> {
    let (_, content, version_ready) = options_file_state(project_name).await?;
    let normalized_fov = uses_normalized_fov(&resolve_mc_version(project_name).await);
    let pending = if version_ready {
        None
    } else {
        read_pending_options(project_name).await?
    };
    let mut options = match pending {
        Some(pending) => pending,
        None => content
            .as_deref()
            .map(|c| parse_options(c, normalized_fov))
            .unwrap_or_default(),
    };
    let available_resource_packs = list_resource_packs(project_name).await?;
    normalize_resource_packs(&mut options.resource_packs, &available_resource_packs);
    let has_global = global_options_content().await?.is_some();

    Ok(GameOptionsData {
        options,
        version_ready,
        available_resource_packs,
        has_global,
    })
}
pub(super) async fn write_options_file(path: &PathBuf, content: &str) -> Result<()> {
    ensure_parent_dir_with(path, "папку").await?;
    write_atomic(path, content.as_bytes())
        .await
        .with_context(|| format!("Не удалось записать {:?}", path))?;
    Ok(())
}
pub(super) async fn save_game_options_inner(
    project_name: &str,
    options: &GameOptions,
) -> Result<()> {
    let (path, content, version_ready) = options_file_state(project_name).await?;

    if !version_ready {
        write_pending_options(project_name, options).await?;
        log_info!(
            "[game-options] Настройки игры проекта {} сохранены до установки: применятся при установке игры",
            project_name
        );
        return Ok(());
    }

    let normalized_fov = uses_normalized_fov(&resolve_mc_version(project_name).await);
    let merged = merge_options(content.as_deref(), options, normalized_fov);
    write_options_file(&path, &merged).await?;

    log_info!(
        "[game-options] Настройки игры проекта {} сохранены",
        project_name
    );
    Ok(())
}
pub(super) async fn save_global_game_options_inner(options: &GameOptions) -> Result<()> {
    let result = async {
        let path = global_options_file_path()?;
        let content =
            serde_json::to_string_pretty(options).context("Не удалось сериализовать настройки")?;
        write_options_file(&path, &content).await?;

        log_info!("[game-options] Общие настройки игры сохранены");
        Ok(())
    }
    .await;

    LauncherError::classify(result, LauncherError::GameOptions)
}
pub(super) async fn import_global_game_options_inner() -> Result<Option<GameOptions>> {
    let content = global_options_content().await?;
    match content {
        Some(content) => {
            let options = LauncherError::classify(
                serde_json::from_str::<GameOptions>(&content)
                    .context("Повреждён файл общих настроек игры"),
                LauncherError::GameOptions,
            )?;
            Ok(Some(options))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests;
