use tokio::sync::Mutex;

use crate::launcher_server::downloader::{
    download_launcher_server_file, fetch_sync_entries, require_api_client, ApiContext,
};
use crate::log_info;
use crate::minecraft::check_targets::check_minecraft_integrity;
use crate::state::config::current_project_config;
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::utils::env_info::{is_safe_relative_path, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::integrity::{check_integrity, IntegrityReport, IntegrityTarget};
use crate::utils::tauri_err::CommandResult;

#[tauri::command]
pub async fn check_files_integrity(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<IntegrityReport> {
    let _guard = crate::state::launch_state::try_acquire_launch_step()?;
    let project = current_project_config(state.inner()).await?;

    let mut report = check_minecraft_integrity(&project).await?;

    if project.online {
        let mods_report = check_mods_integrity(&project, state.inner()).await?;
        report.merge(mods_report);
    } else {
        log_info!(
            "[integrity] Одиночный профиль {}, моды не проверяются",
            project.project_name
        );
    }

    Ok(report)
}

async fn check_mods_integrity(
    project: &ProjectConfig,
    state: &Mutex<GlobalState>,
) -> anyhow::Result<IntegrityReport> {
    let ApiContext { client, server_url } = require_api_client(state).await?;
    let base_path = launcher_path(Some(&project.project_name))?;

    let sync_list = fetch_sync_entries(&client, &server_url, &project.project_name).await?;
    check_integrity(
        &base_path,
        collect_launcher_server_targets(&sync_list)?,
        "mods.check",
        "Моды",
        download_launcher_server_file(client, server_url),
    )
    .await
}

fn collect_launcher_server_targets(
    file_list: &std::collections::HashMap<String, String>,
) -> anyhow::Result<Vec<IntegrityTarget>> {
    let mut targets = Vec::new();
    for (key, hash) in file_list {
        if !is_safe_relative_path(key) {
            anyhow::bail!(LauncherError::InvalidModFilename(key.clone()));
        }
        targets.push(IntegrityTarget::sha1_launcher(key, hash));
    }
    Ok(targets)
}

#[cfg(test)]
mod tests;
