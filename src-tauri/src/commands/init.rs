use anyhow::Result;
use std::time::Duration;
use tauri::State;
use tokio::sync::Mutex;

use crate::launcher_server::fetch_project_config;
use crate::log_err;
use crate::state::config::{load_repaired_project_config, update_project_config};
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::state::launcher_config::LauncherConfig;
use crate::utils::tauri_err::CommandResult;

const SERVER_FOLDERS_REFRESH_TIMEOUT: Duration = Duration::from_secs(5);

#[tauri::command]
pub async fn initialize_launcher(
    state: State<'_, Mutex<GlobalState>>,
    parent_path: String,
) -> CommandResult<LauncherConfig> {
    Ok(crate::init::init_launcher(&state, &parent_path).await?)
}

#[tauri::command]
pub async fn initialize_project(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
) -> CommandResult<ProjectConfig> {
    let _guard = crate::state::launch_state::try_acquire_launch_step()?;
    Ok(initialize_project_inner(state.inner(), &project_name).await?)
}

async fn initialize_project_inner(
    state: &Mutex<GlobalState>,
    project_name: &str,
) -> Result<ProjectConfig> {
    crate::state::launch_state::clear_launch_cancel();
    let config = load_repaired_project_config(state, project_name).await?;
    Ok(refresh_server_folders(state, config).await)
}

async fn refresh_server_folders(
    state: &Mutex<GlobalState>,
    config: ProjectConfig,
) -> ProjectConfig {
    if !config.online {
        return config;
    }
    let Some(server_url) = config.resolved_server_url() else {
        return config;
    };
    let fetched = tokio::time::timeout(
        SERVER_FOLDERS_REFRESH_TIMEOUT,
        fetch_project_config(&server_url),
    )
    .await;
    let remote = match fetched {
        Ok(Ok(remote)) => remote,
        Ok(Err(e)) => {
            log_err!(
                "[config] Не удалось обновить syncFolders/additiveFolders проекта {}: {e:#}",
                config.project_name
            );
            return config;
        }
        Err(_) => {
            log_err!(
                "[config] Сервер не ответил за 5 секунд при обновлении syncFolders/additiveFolders проекта {}",
                config.project_name
            );
            return config;
        }
    };
    let sync_folders = remote.normalized_sync_folders();
    let additive_folders = remote.normalized_additive_folders();
    if sync_folders == config.sync_folders && additive_folders == config.additive_folders {
        return config;
    }
    match update_project_config(state, async |stored: &mut ProjectConfig| {
        if stored.project_name == config.project_name {
            stored.sync_folders = sync_folders.clone();
            stored.additive_folders = additive_folders.clone();
        }
        Ok(())
    })
    .await
    {
        Ok(updated) if updated.project_name == config.project_name => updated,
        Ok(_) => config,
        Err(e) => {
            log_err!(
                "[config] Не удалось сохранить syncFolders/additiveFolders проекта {}: {e:#}",
                config.project_name
            );
            config
        }
    }
}

#[tauri::command]
pub async fn set_initialized(state: State<'_, Mutex<GlobalState>>) -> CommandResult<ProjectConfig> {
    update_project_config(&state, async |config: &mut ProjectConfig| {
        config.initialized = true;
        Ok(())
    })
    .await
    .map_err(Into::into)
}

#[cfg(test)]
mod tests;
