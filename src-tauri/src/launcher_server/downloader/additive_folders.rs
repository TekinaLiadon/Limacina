use crate::state::dto::GlobalState;
use anyhow::Result;
use tokio::sync::Mutex;

use super::files::{sync_folder_set, FilesSyncReport, ADDITIVE_SOURCE};
use super::list::fetch_additive_files_list;

pub async fn download_additive_files(
    project_name: String,
    state: &Mutex<GlobalState>,
) -> Result<FilesSyncReport> {
    let config = state.lock().await.project_config.clone();
    let folders = config.normalized_additive_folders();
    let sync = sync_folder_set(
        &project_name,
        state,
        &ADDITIVE_SOURCE,
        &folders,
        "[additive] Список additiveFolders пуст — синхронизация пропущена",
        "Не удалось синхронизировать добавочные папки",
        |client, server_url, project_name| {
            Box::pin(fetch_additive_files_list(client, server_url, project_name))
        },
    )
    .await?;

    Ok(sync.map_or_else(FilesSyncReport::default, |sync| sync.report))
}

#[cfg(test)]
mod tests;
