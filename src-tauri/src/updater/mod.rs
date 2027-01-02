pub mod version;

pub use version::{
    compare_with_current, get_launcher_versions_for_platform, is_timeout_error, UpdateInfo,
    UpdateRelease,
};

use anyhow::Result;
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

use crate::utils::errors::LauncherError;

pub const STARTUP_CHECK_TIMEOUT: Duration = Duration::from_secs(3);

pub fn updater_pubkey(app: &AppHandle) -> Option<String> {
    let pubkey = app
        .config()
        .plugins
        .0
        .get("updater")?
        .get("pubkey")?
        .as_str()?;
    Some(pubkey.trim().to_string()).filter(|key| !key.is_empty())
}

fn valid_version(version: &str) -> bool {
    !version.is_empty()
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '+')
        && version.starts_with(|c: char| c.is_ascii_alphanumeric())
        && version.split('.').all(|segment| !segment.is_empty())
}

fn update_endpoint(server_url: &str, version: Option<&str>) -> Result<url::Url> {
    let endpoint = match version {
        Some(v) if valid_version(v) => format!("{server_url}/v1/launcher/update/{v}/latest.json"),
        Some(v) => {
            return Err(LauncherError::Update(format!("Некорректная версия: {v}")).into());
        }
        None => format!("{server_url}/v1/launcher/update/latest.json"),
    };
    let parsed: url::Url = endpoint.parse().map_err(|e| {
        LauncherError::Update(format!("Не удалось разобрать адрес обновлений: {e:#}"))
    })?;
    Ok(parsed)
}

pub fn updater_builder(
    app: &AppHandle,
    version: Option<&str>,
) -> Result<tauri_plugin_updater::UpdaterBuilder> {
    if updater_pubkey(app).is_none() {
        return Err(LauncherError::Update(
            "Обновления отключены: не задан plugins.updater.pubkey в tauri.conf.json".to_string(),
        )
        .into());
    }
    let server_url =
        crate::utils::env_info::default_server_url().ok_or(LauncherError::UpdateServerMissing)?;
    let endpoint = update_endpoint(&server_url, version)?;

    let builder = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|e| LauncherError::Update(format!("Не удалось задать адрес обновлений: {e:#}")))?;
    let builder = match crate::utils::install_id::install_id() {
        Some(id) => builder
            .header(crate::utils::install_id::LAUNCHER_ID_HEADER, id)
            .map_err(|e| {
                LauncherError::Update(format!("Не удалось задать заголовок обновлений: {e:#}"))
            })?,
        None => builder,
    };
    if version.is_some() {
        Ok(builder.version_comparator(|_, _| true))
    } else {
        Ok(builder)
    }
}

#[cfg(test)]
mod tests;
