use crate::utils::errors::LauncherError;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tokio::sync::Mutex;

use crate::java::find_java_executable;
use crate::log_info;
use crate::state::config::{
    ensure_project_selected, load_repaired_project_config, update_project_config,
    validated_project_name,
};
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::utils::blocking;
use crate::utils::env_info::launcher_path;
use crate::utils::fs_ops::remove_dir_if_exists;
use crate::utils::java::extract_java_major;
use crate::utils::path_access::{resolve_selected_directory, resolve_selected_executable};
use crate::utils::tauri_err::CommandResult;

#[tauri::command]
pub async fn save_settings_project(
    state: tauri::State<'_, Mutex<GlobalState>>,
    config: ProjectConfig,
) -> CommandResult<ProjectConfig> {
    let saved = save_project_settings(&state, config).await?;
    Ok(saved)
}

async fn save_project_settings(
    state: &Mutex<GlobalState>,
    config: ProjectConfig,
) -> Result<ProjectConfig> {
    update_project_config(state, async |stored: &mut ProjectConfig| {
        if config.project_name != stored.project_name {
            bail!(LauncherError::ProjectSettingsMismatch(
                config.project_name.clone(),
                stored.project_name.clone(),
            ));
        }
        if let Some(cores) = config.cpu_cores {
            let available = crate::utils::env_info::available_cpu_cores()?;
            if cores == 0 || cores > available {
                bail!(LauncherError::InvalidInput(format!(
                    "Некорректное число ядер CPU: {cores}. Допустимо от 1 до {available}"
                )));
            }
        }
        let java_version = if stored.java_path == config.java_path {
            stored.java_version
        } else {
            config.java_version
        };
        let online = stored.online;
        let server_url = stored.server_url.clone();
        let initialized = stored.initialized;
        let sync_folders = stored.sync_folders.clone();
        let additive_folders = stored.additive_folders.clone();
        let mut incoming = config;
        incoming.java_version = java_version;
        incoming.online = online;
        incoming.server_url = server_url;
        incoming.initialized = initialized;
        incoming.sync_folders = sync_folders;
        incoming.additive_folders = additive_folders;
        *stored = incoming;
        Ok(())
    })
    .await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaProbe {
    pub java_path: String,
    pub java_version: u32,
}

#[tauri::command]
pub async fn select_java_folder(app: tauri::AppHandle) -> CommandResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;

    let picked = blocking(
        "Не удалось открыть диалог выбора папки Java",
        move || app.dialog().file().blocking_pick_folder(),
    )
    .await?;
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let folder = file_path.into_path().map_err(|e| {
        anyhow::anyhow!(LauncherError::Java(format!(
            "Некорректный путь из диалога: {e}"
        )))
    })?;
    crate::utils::path_access::approve_selected_directory(&folder)?;
    Ok(Some(folder.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn probe_java_version(path: String) -> CommandResult<JavaProbe> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(LauncherError::Java("Не указана папка с Java".to_string()).into());
    }
    let dir = PathBuf::from(trimmed);
    if !dir.is_absolute() {
        return Err(LauncherError::Java(format!(
            "Путь к папке Java должен быть абсолютным: {trimmed}"
        ))
        .into());
    }
    let is_dir = tokio::fs::metadata(&dir)
        .await
        .map(|metadata| metadata.is_dir())
        .unwrap_or(false);
    if !is_dir {
        return Err(
            LauncherError::Java(format!("Папка {trimmed} не существует или недоступна")).into(),
        );
    }
    let dir = resolve_selected_directory(trimmed)?;
    let search_dir = dir.clone();
    let executable = blocking(
        "Поиск Java в выбранной папке",
        move || find_java_executable(&search_dir),
    )
    .await?
    .context("В выбранной папке не найден исполняемый файл Java (bin/java)")?;
    let executable = resolve_selected_executable(&dir, &executable)?;
    let output = tokio::process::Command::new(&executable)
        .arg("-version")
        .output()
        .await
        .context("Не удалось запустить java -version")?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let major = extract_java_major(&text)
        .ok_or_else(|| anyhow::anyhow!("Не удалось определить версию Java в выбранной папке"))?;
    Ok(JavaProbe {
        java_path: executable.to_string_lossy().into_owned(),
        java_version: major,
    })
}

#[tauri::command]
pub async fn available_cpu_cores() -> CommandResult<u16> {
    Ok(crate::utils::env_info::available_cpu_cores()?)
}

#[tauri::command]
pub async fn load_settings_project(
    state: tauri::State<'_, Mutex<GlobalState>>,
    project_name: String,
) -> CommandResult<ProjectConfig> {
    Ok(load_settings_project_inner(&state, &project_name).await?)
}

async fn load_settings_project_inner(
    state: &Mutex<GlobalState>,
    project_name: &str,
) -> Result<ProjectConfig> {
    load_repaired_project_config(state, project_name).await
}

#[tauri::command]
pub async fn clear_minecraft_config(
    state: tauri::State<'_, Mutex<GlobalState>>,
    project_name: String,
) -> CommandResult<String> {
    let project_name = validated_project_name(&project_name)?;
    let keep_old_configs = {
        let guard = state.lock().await;
        guard
            .launcher_config
            .as_ref()
            .map(|c| c.keep_old_configs)
            .unwrap_or(false)
    };

    clear_minecraft_config_inner(project_name, keep_old_configs)
        .await
        .map_err(Into::into)
}

static CLEAR_CONFIG_LOCK: Mutex<()> = Mutex::const_new(());

async fn move_staging_to_old_config(game_dir: &Path) -> Result<()> {
    let old_dir = game_dir.join("old_config");
    remove_dir_if_exists(&old_dir)
        .await
        .with_context(|| format!("Не удалось удалить старую папку {:?}", old_dir))?;
    let staging_dir = game_dir.join("old_config.part");
    tokio::fs::rename(&staging_dir, &old_dir)
        .await
        .with_context(|| format!("Не удалось переименовать папку {:?}", staging_dir))?;
    Ok(())
}

async fn clear_minecraft_config_inner(
    project_name: &str,
    keep_old_configs: bool,
) -> Result<String> {
    let _guard = CLEAR_CONFIG_LOCK.lock().await;
    ensure_project_selected(project_name)?;

    let game_dir = launcher_path(Some(project_name))?;
    let config_dir = game_dir.join("config");

    if !tokio::fs::try_exists(&config_dir).await.unwrap_or(false) {
        let staging_dir = game_dir.join("old_config.part");
        if tokio::fs::try_exists(&staging_dir).await.unwrap_or(false) {
            if keep_old_configs {
                move_staging_to_old_config(&game_dir).await?;
                log_info!(
                    "Завершён прерванный перенос конфигов проекта {} в old_config",
                    project_name
                );
                return Ok("Конфиги перемещены в резервную копию".to_string());
            }
            remove_dir_if_exists(&staging_dir)
                .await
                .with_context(|| format!("Не удалось удалить папку {:?}", staging_dir))?;
            log_info!("Удалена прерванная копия конфигов проекта {}", project_name);
            return Ok("Папка конфигов удалена".to_string());
        }
        return Ok("Папка конфигов отсутствует".to_string());
    }

    if keep_old_configs {
        let staging_dir = game_dir.join("old_config.part");
        tokio::fs::rename(&config_dir, &staging_dir)
            .await
            .with_context(|| format!("Не удалось переименовать папку {:?}", config_dir))?;
        move_staging_to_old_config(&game_dir).await?;
        log_info!("Конфиги проекта {} перемещены в old_config", project_name);
        Ok("Конфиги перемещены в резервную копию".to_string())
    } else {
        remove_dir_if_exists(&config_dir)
            .await
            .with_context(|| format!("Не удалось удалить папку {:?}", config_dir))?;
        log_info!("Папка config проекта {} удалена", project_name);
        Ok("Папка конфигов удалена".to_string())
    }
}

#[cfg(test)]
mod tests;
