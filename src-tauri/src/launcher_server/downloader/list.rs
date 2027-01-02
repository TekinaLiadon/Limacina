use crate::log_err;
use crate::log_info;
use crate::state::dto::GlobalState;
use crate::step_try;
use crate::utils::errors::LauncherError;
use crate::utils::http::MAX_JSON_BODY_BYTES;
use crate::utils::step_events::StepHandle;
use anyhow::Result;
use reqwest::Client;
use std::collections::HashMap;
use tokio::sync::Mutex;

use super::auth::{online_api_context, ApiContext};
use super::files::{SyncSource, ADDITIVE_SOURCE, SYNC_SOURCE};

pub(crate) use super::files::file_downloader as download_launcher_server_file;

pub(super) const LIST_PAGE_SIZE: usize = 200;
const MAX_LIST_PAGES: usize = 1000;

async fn fetch_hash_page(
    client: &Client,
    url: &str,
    project_name: &str,
    source: &SyncSource,
) -> Result<(HashMap<String, String>, Option<u64>)> {
    log_info!(
        "{} Запрос списка {}: {}",
        source.log_prefix,
        source.noun,
        url
    );
    let (list, total) = crate::utils::http::fetch_hash_map(
        client,
        url,
        MAX_JSON_BODY_BYTES,
        || format!("Не удалось отправить запрос на {url}"),
        |status, body| {
            log_err!("{} Сервер вернул {}: {}", source.log_prefix, status, body);
            format!(
                "Сервер {} вернул {status} (проект: {project_name}): {body}",
                source.noun
            )
        },
        |error| {
            LauncherError::LauncherServer(format!(
                "Не удалось распарсить JSON списка {} (проект: {project_name}): {error:#}",
                source.noun
            ))
            .into()
        },
    )
    .await?;

    for (key, hash) in &list {
        if hash.trim().is_empty() {
            let message = format!("Сервер передал пустой хеш для {key} (проект: {project_name})");
            log_err!("{} {}", source.log_prefix, message);
            return Err(LauncherError::LauncherServer(message).into());
        }
    }

    Ok((list, total))
}

async fn fetch_hash_map_entries(
    client: &Client,
    server_url: &str,
    project_name: &str,
    source: &SyncSource,
) -> Result<HashMap<String, String>> {
    let url = format!("{}{}", server_url, source.endpoint);
    let (list, _) = fetch_hash_page(client, &url, project_name, source).await?;
    log_info!(
        "{} Получено {}: {}",
        source.log_prefix,
        source.noun,
        list.len()
    );
    Ok(list)
}

pub(super) async fn fetch_hash_map(
    client: &Client,
    server_url: &str,
    project_name: &str,
    source: &SyncSource,
) -> Result<HashMap<String, String>> {
    let list_step = StepHandle::start(source.list_step_id, source.list_step_label);
    let list = step_try!(
        list_step,
        fetch_hash_map_entries(client, server_url, project_name, source).await
    );
    list_step.finish(false);
    Ok(list)
}

async fn fetch_folder_list(
    client: &Client,
    server_url: &str,
    project_name: &str,
    source: &SyncSource,
) -> Result<HashMap<String, String>> {
    let mut merged: HashMap<String, String> = HashMap::new();
    let mut offset = 0usize;
    let mut pages = 0usize;
    loop {
        if crate::state::launch_state::is_launch_cancelled() {
            return Err(LauncherError::Cancelled.into());
        }
        if pages >= MAX_LIST_PAGES {
            return Err(LauncherError::LauncherServer(format!(
                "Сервер не завершил пагинацию списка {}",
                source.noun
            ))
            .into());
        }
        let url = format!(
            "{}{}?offset={offset}&limit={LIST_PAGE_SIZE}",
            server_url, source.endpoint
        );
        let (page, total) = fetch_hash_page(client, &url, project_name, source).await?;
        pages += 1;
        let page_len = page.len();
        if !page.is_empty() && page.iter().all(|(key, hash)| merged.get(key) == Some(hash)) {
            return Err(LauncherError::LauncherServer(format!(
                "Сервер повторяет страницу списка {}",
                source.noun
            ))
            .into());
        }
        merged.extend(page);
        offset += page_len;
        if merged.len() < offset {
            log_err!(
                "{} Страницы перекрываются: уникальных {} из {} записей",
                source.log_prefix,
                merged.len(),
                offset
            );
        }
        if page_len == 0 {
            break;
        }
        match total {
            Some(total) if offset as u64 >= total => break,
            Some(_) => {}
            None if page_len < LIST_PAGE_SIZE => break,
            None => {}
        }
    }
    Ok(merged)
}

pub(crate) async fn fetch_sync_entries(
    client: &Client,
    server_url: &str,
    project_name: &str,
) -> Result<HashMap<String, String>> {
    fetch_folder_list(client, server_url, project_name, &SYNC_SOURCE).await
}

async fn fetch_folder_files_list(
    client: &Client,
    server_url: &str,
    project_name: &str,
    source: &SyncSource,
) -> Result<Option<HashMap<String, String>>> {
    let list_step = StepHandle::start(source.list_step_id, source.list_step_label);
    match fetch_folder_list(client, server_url, project_name, source).await {
        Ok(list) => {
            log_info!(
                "{} Получено {}: {}",
                source.log_prefix,
                source.noun,
                list.len()
            );
            list_step.finish(false);
            Ok(Some(list))
        }
        Err(e)
            if super::super::is_unauthorized_error(&e) || LauncherError::is_cancelled_error(&e) =>
        {
            list_step.fail(e.to_string());
            Err(e)
        }
        Err(e) => {
            log_err!(
                "{} Список недоступен, синхронизация пропущена: {e:#}",
                source.log_prefix
            );
            list_step.finish(true);
            Ok(None)
        }
    }
}

pub(super) async fn fetch_sync_files_list(
    client: &Client,
    server_url: &str,
    project_name: &str,
) -> Result<Option<HashMap<String, String>>> {
    fetch_folder_files_list(client, server_url, project_name, &SYNC_SOURCE).await
}

pub(super) async fn fetch_additive_files_list(
    client: &Client,
    server_url: &str,
    project_name: &str,
) -> Result<Option<HashMap<String, String>>> {
    fetch_folder_files_list(client, server_url, project_name, &ADDITIVE_SOURCE).await
}

pub(super) async fn fetch_online_list(
    project_name: &str,
    state: &Mutex<GlobalState>,
    source: &SyncSource,
) -> Result<Option<(ApiContext, HashMap<String, String>)>> {
    let Some(ctx) = online_api_context(project_name, state, source).await? else {
        return Ok(None);
    };
    let list = fetch_hash_map(&ctx.client, &ctx.server_url, project_name, source).await?;
    Ok(Some((ctx, list)))
}

#[cfg(test)]
mod tests;
