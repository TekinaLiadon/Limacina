use serde::Serialize;
use sysinfo::System;
use tauri::{AppHandle, Runtime, State};
use tokio::sync::Mutex;

use crate::log_err;
use crate::state::dto::GlobalState;
use crate::state::launcher_config::LauncherConfig;
use crate::utils::blocking;
use crate::utils::env_info::{
    default_server_url, get_default_project_name, get_home_dir, get_launcher_name, is_offline_build,
};
use crate::utils::errors::LauncherError;
use crate::utils::install_id::{compute_install_id_blocking, set_install_id};
use crate::utils::tauri_err::CommandResult;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInitData {
    pub launcher_name: String,
    pub default_parent_path: String,
    pub launcher_config: Option<LauncherConfig>,
    pub version: String,
    pub total_memory_mb: u64,
    pub offline_build: bool,
    pub env_project_name: Option<String>,
}

static LAUNCHER_CONFIG_WRITE_LOCK: Mutex<()> = Mutex::const_new(());

pub(crate) async fn update_launcher_config(
    state: &Mutex<GlobalState>,
    mutate: impl FnOnce(&mut LauncherConfig),
) -> anyhow::Result<LauncherConfig> {
    let _write_guard = LAUNCHER_CONFIG_WRITE_LOCK.lock().await;

    let mut config = match state.lock().await.launcher_config.clone() {
        Some(config) => config,
        None => load_launcher_config().await?,
    };

    mutate(&mut config);

    let saved_config = config.clone();
    blocking("Не удалось записать конфиг", move || saved_config.save()).await??;

    {
        let mut guard = state.lock().await;
        guard.launcher_config = Some(config.clone());
    }

    Ok(config)
}

async fn load_launcher_config() -> anyhow::Result<LauncherConfig> {
    match blocking("Не удалось прочитать конфиг", LauncherConfig::load).await
    {
        Ok(Ok(config)) => Ok(config.unwrap_or_default()),
        Ok(Err(e)) | Err(e) => Err(anyhow::Error::new(LauncherError::DiskIo(format!(
            "Не удалось прочитать конфиг лаунчера: {}",
            e
        )))),
    }
}

#[tauri::command]
pub async fn get_app_init_data(state: State<'_, Mutex<GlobalState>>) -> CommandResult<AppInitData> {
    Ok(get_app_init_data_inner(&state).await?)
}

async fn get_app_init_data_inner(state: &Mutex<GlobalState>) -> anyhow::Result<AppInitData> {
    let (config, version) = {
        let _write_guard = LAUNCHER_CONFIG_WRITE_LOCK.lock().await;

        let mut config = match blocking("Не удалось прочитать конфиг", LauncherConfig::load).await
        {
            Ok(Ok(config)) => config,
            Ok(Err(e)) | Err(e) => {
                log_err!("Не удалось прочитать конфиг лаунчера при инициализации: {e:#}");
                None
            }
        };

        if let Some(ref mut cfg) = config {
            let mut changed = cfg.apply_default_project();
            changed |= cfg.normalize_current_project();
            if cfg.install_id.is_none() {
                let id = blocking(
                    "Не удалось вычислить ID установки",
                    compute_install_id_blocking,
                )
                .await?;
                cfg.install_id = Some(id);
                changed = true;
            }
            if changed {
                let cfg_clone = cfg.clone();
                match blocking("Не удалось записать конфиг", move || cfg_clone.save()).await
                {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) | Err(e) => {
                        log_err!("Не удалось сохранить конфиг лаунчера при инициализации: {e:#}")
                    }
                }
            }
        }

        let install_id = match config.as_ref().and_then(|cfg| cfg.install_id.clone()) {
            Some(id) => id,
            None => {
                blocking(
                    "Не удалось вычислить ID установки",
                    compute_install_id_blocking,
                )
                .await?
            }
        };
        set_install_id(&install_id);

        let version;
        {
            let mut guard = state.lock().await;
            guard.launcher_config = config.clone();
            version = guard.app_version.clone();
        }
        (config, version)
    };

    let default_parent_path = get_home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut sys = System::new();
    sys.refresh_memory();
    let total_memory_mb = sys.total_memory() / 1024 / 1024;

    let env_project_name = if is_offline_build() {
        None
    } else {
        let name = get_default_project_name();
        (!name.is_empty()).then_some(name)
    };

    Ok(AppInitData {
        launcher_name: get_launcher_name(),
        default_parent_path,
        launcher_config: config,
        version,
        total_memory_mb,
        offline_build: default_server_url().is_none(),
        env_project_name,
    })
}

#[tauri::command]
pub async fn save_launcher_config(
    state: State<'_, Mutex<GlobalState>>,
    parent_path: String,
) -> CommandResult<LauncherConfig> {
    Ok(save_launcher_config_inner(&state, parent_path).await?)
}

async fn save_launcher_config_inner(
    state: &Mutex<GlobalState>,
    parent_path: String,
) -> anyhow::Result<LauncherConfig> {
    let launcher_path =
        crate::init::ensure_launcher_dirs(&parent_path, "Не удалось создать папки").await?;

    let config = update_launcher_config(state, |config| {
        config.launcher_path = launcher_path;
    })
    .await?;

    Ok(config)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSettingsPayload {
    pub discord_activity: bool,
    pub keep_old_configs: bool,
    pub download_speed_limit: Option<u64>,
    pub auto_update: bool,
    pub system_notifications: bool,
    pub debug_mode: bool,
    pub start_with_system: bool,
    pub close_after_launch: bool,
    pub minimize_to_tray: bool,
}

pub(crate) fn apply_launcher_settings<R: Runtime>(
    app: &AppHandle<R>,
    config: &LauncherConfig,
    discord_action: impl FnOnce(bool),
) {
    crate::utils::bandwidth::set_limit(config.download_speed_limit);
    crate::utils::logger_utils::set_console_emit_enabled(config.debug_mode);
    crate::utils::logger_utils::set_game_output_enabled(config.debug_mode);
    crate::tray::set_minimize_to_tray(app, config.minimize_to_tray);
    discord_action(config.discord_activity);
}

#[tauri::command]
pub async fn save_launcher_settings(
    app: tauri::AppHandle,
    state: State<'_, Mutex<GlobalState>>,
    settings: LauncherSettingsPayload,
) -> CommandResult<LauncherConfig> {
    let config = update_launcher_config(&state, |config| {
        config.discord_activity = settings.discord_activity;
        config.keep_old_configs = settings.keep_old_configs;
        config.download_speed_limit = settings.download_speed_limit;
        config.auto_update = settings.auto_update;
        config.system_notifications = settings.system_notifications;
        config.debug_mode = settings.debug_mode;
        config.start_with_system = settings.start_with_system;
        config.close_after_launch = settings.close_after_launch;
        config.minimize_to_tray = settings.minimize_to_tray;
    })
    .await?;

    apply_launcher_settings(&app, &config, |enabled| {
        tauri::async_runtime::spawn(crate::discord::set_enabled(enabled));
    });

    Ok(config)
}

#[tauri::command]
pub async fn save_theme(
    state: State<'_, Mutex<GlobalState>>,
    theme: String,
) -> CommandResult<LauncherConfig> {
    update_launcher_config(&state, |config| {
        config.theme = theme.clone();
    })
    .await
    .map_err(Into::into)
}

#[tauri::command]
pub async fn save_animations_enabled(
    state: State<'_, Mutex<GlobalState>>,
    animations_enabled: bool,
) -> CommandResult<LauncherConfig> {
    update_launcher_config(&state, |config| {
        config.animations_enabled = animations_enabled;
    })
    .await
    .map_err(Into::into)
}

#[cfg(test)]
mod tests;
