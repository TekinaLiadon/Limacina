use crate::log_err;
use crate::log_info;
use crate::state::dto::GlobalState;
use crate::step_try;
use crate::utils::errors::LauncherError;
use crate::utils::http::{read_body_capped, read_error_body_text};
use crate::utils::step_events::StepHandle;
use anyhow::Result;
use reqwest::Client;
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::sync::Mutex;

use super::auth::{online_api_context, ApiContext};
use super::files::{download_file, SyncSource, ADDITIVE_SOURCE, SYNC_SOURCE};

#[cfg(test)]
use mockito::{Matcher, Server};

const MAX_LIST_BODY_BYTES: u64 = 16 * 1024 * 1024;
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
    let response = crate::utils::http::send_launcher_server(client.get(url))
        .await
        .map_err(|e| {
            if LauncherError::is_cancelled_error(&e) {
                return e;
            }
            LauncherError::LauncherServer(format!("Не удалось отправить запрос на {url}: {e:#}"))
                .into()
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = read_error_body_text(response, url).await;
        log_err!("{} Сервер вернул {}: {}", source.log_prefix, status, body);
        return Err(LauncherError::HttpStatus {
            status: status.as_u16(),
            message: format!(
                "Сервер {} вернул {status} (проект: {project_name}): {body}",
                source.noun
            ),
        }
        .into());
    }

    let total = response
        .headers()
        .get("x-total-count")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());

    let response_bytes = read_body_capped(response, url, MAX_LIST_BODY_BYTES).await?;
    let response_text = String::from_utf8_lossy(&response_bytes).into_owned();

    let list: HashMap<String, String> = serde_json::from_str(&response_text).map_err(|e| {
        LauncherError::LauncherServer(format!(
            "Не удалось распарсить JSON списка {} (проект: {project_name}): {e:#}",
            source.noun
        ))
    })?;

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

pub(crate) fn download_launcher_server_file(
    client: Client,
    server_url: String,
) -> impl Fn(String, PathBuf) -> futures::future::BoxFuture<'static, Result<(), anyhow::Error>>
       + Send
       + Sync
       + 'static {
    move |url: String, dest: PathBuf| {
        let client = client.clone();
        let server_url = server_url.clone();
        Box::pin(async move { download_file(&client, &dest, &url, &server_url).await })
    }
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
pub(super) async fn mock_sync_page(
    server: &mut Server,
    offset: usize,
    body: serde_json::Value,
    total: Option<&str>,
) -> mockito::Mock {
    let mut mock = server
        .mock("GET", "/v1/launcher/files/sync")
        .match_query(Matcher::Regex(format!(
            "offset={offset}&limit={LIST_PAGE_SIZE}"
        )))
        .with_status(200)
        .with_body(body.to_string());
    if let Some(total) = total {
        mock = mock.with_header("x-total-count", total);
    }
    mock.create_async().await
}

#[cfg(test)]
mod mock_server_tests {
    use super::super::auth::reset_auth_client_cache;
    use super::super::files::{api_context, assert_failed, assert_finished};
    use super::*;
    use mockito::{Matcher, Server};
    use serde_json::json;

    #[tokio::test]
    async fn fetch_sync_list_merges_all_pages_by_total_count() {
        let mut server = Server::new_async().await;
        let first = mock_sync_page(
            &mut server,
            0,
            json!({"configs/a.json": "hash-a"}),
            Some("2"),
        )
        .await;
        let second = mock_sync_page(
            &mut server,
            1,
            json!({"configs/b.json": "hash-b"}),
            Some("2"),
        )
        .await;

        let ctx = api_context(&server).await;
        let list = fetch_sync_entries(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect("список обязательных файлов");

        assert_eq!(list.len(), 2, "страницы должны склеиться: {list:?}");
        assert_eq!(
            list.get("configs/a.json").map(String::as_str),
            Some("hash-a")
        );
        assert_eq!(
            list.get("configs/b.json").map(String::as_str),
            Some("hash-b")
        );
        first.assert_async().await;
        second.assert_async().await;
    }

    #[tokio::test]
    async fn fetch_sync_list_stops_on_short_page_without_total_count() {
        let mut server = Server::new_async().await;
        let first = mock_sync_page(&mut server, 0, json!({"configs/a.json": "hash-a"}), None).await;
        let no_second = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Regex("offset=1&".to_string()))
            .expect(0)
            .create_async()
            .await;

        let ctx = api_context(&server).await;
        let list = fetch_sync_entries(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect("список обязательных файлов");

        assert_eq!(list.len(), 1);
        first.assert_async().await;
        no_second.assert_async().await;
    }

    #[tokio::test]
    async fn fetch_sync_list_fails_on_repeated_page() {
        let mut server = Server::new_async().await;
        let first = mock_sync_page(
            &mut server,
            0,
            json!({"configs/a.json": "hash-a"}),
            Some("5"),
        )
        .await;
        let repeated = mock_sync_page(
            &mut server,
            1,
            json!({"configs/a.json": "hash-a"}),
            Some("5"),
        )
        .await;

        let ctx = api_context(&server).await;
        let error = fetch_sync_entries(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect_err("повтор страницы не должен зацикливать синхронизацию");

        assert!(
            error.to_string().contains("повторяет страницу"),
            "ошибка должна называть причину: {error}"
        );
        first.assert_async().await;
        repeated.assert_async().await;
    }

    #[tokio::test]
    async fn fetch_sync_files_list_tolerates_unavailable_endpoint() {
        use crate::utils::step_events::test_capture;

        let _capture = test_capture::CaptureGuard::new();
        let mut server = Server::new_async().await;
        let list_mock = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(404)
            .with_body("not found")
            .create_async()
            .await;

        let ctx = api_context(&server).await;
        let list = fetch_sync_files_list(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect("недоступный эндпоинт не должен быть ошибкой");

        assert!(
            list.is_none(),
            "без эндпоинта синхронизация пропускается: {list:?}"
        );
        list_mock.assert_async().await;
        assert_finished("sync.list");
    }

    #[tokio::test]
    async fn fetch_sync_files_list_skips_on_server_error() {
        use crate::utils::step_events::test_capture;

        let _capture = test_capture::CaptureGuard::new();
        let mut server = Server::new_async().await;
        let list_mock = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(500)
            .with_body("boom")
            .create_async()
            .await;

        let ctx = api_context(&server).await;
        let list = fetch_sync_files_list(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect("ошибка списка синка не должна ломать запуск");

        assert!(
            list.is_none(),
            "при ошибке сервера синхронизация пропускается: {list:?}"
        );
        list_mock.assert_async().await;
        assert_finished("sync.list");
    }

    #[tokio::test]
    async fn fetch_sync_list_accepts_changed_hash_of_known_key() {
        let mut server = Server::new_async().await;
        let first = mock_sync_page(
            &mut server,
            0,
            json!({"configs/a.json": "hash-1"}),
            Some("2"),
        )
        .await;
        let second = mock_sync_page(
            &mut server,
            1,
            json!({"configs/a.json": "hash-2"}),
            Some("2"),
        )
        .await;

        let ctx = api_context(&server).await;
        let list = fetch_sync_entries(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect("обновлённый хеш известного ключа не является повтором страницы");

        assert_eq!(
            list.get("configs/a.json").map(String::as_str),
            Some("hash-2")
        );
        first.assert_async().await;
        second.assert_async().await;
    }

    #[tokio::test]
    async fn fetch_sync_files_list_propagates_unauthorized() {
        use crate::utils::step_events::test_capture;

        let _capture = test_capture::CaptureGuard::new();
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(401)
            .with_body("expired")
            .create_async()
            .await;

        let ctx = api_context(&server).await;
        let error = fetch_sync_files_list(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect_err("401 должен пробрасываться для восстановления сессии");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::HttpStatus { status: 401, .. })
            ),
            "ожидается HttpStatus 401: {error}"
        );
        assert_failed("sync.list");
    }

    #[tokio::test]
    async fn fetch_sync_entries_sends_launcher_id_header() {
        crate::utils::install_id::override_install_id_for_tests("test-install-id");
        reset_auth_client_cache();

        let mut server = Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .match_header("x-launcher-id", "test-install-id")
            .with_status(200)
            .with_body(json!({"mods/a.jar": "hash1"}).to_string())
            .create_async()
            .await;

        let ctx = api_context(&server).await;
        let _ = fetch_sync_entries(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect("список синхронизации");

        mock.assert_async().await;
    }

    #[tokio::test]
    async fn fetch_sync_entries_fails_on_server_error() {
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(500)
            .with_body("boom")
            .create_async()
            .await;

        let ctx = api_context(&server).await;
        let error = fetch_sync_entries(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect_err("сервер вернул 500");

        assert!(error.to_string().contains("500"), "{}", error);
    }

    #[tokio::test]
    async fn fetch_sync_entries_rejects_oversized_list_body() {
        let mut server = Server::new_async().await;
        let padding = "a".repeat(MAX_LIST_BODY_BYTES as usize);
        server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(format!("{{\"mods/a.jar\": \"{padding}\"}}"))
            .create_async()
            .await;

        let ctx = api_context(&server).await;
        let error = fetch_sync_entries(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect_err("список сверх лимита должен отклоняться");

        assert!(
            error.chain().any(|cause| matches!(
                cause.downcast_ref::<LauncherError>(),
                Some(LauncherError::SizeLimit(_))
            )),
            "ожидался SizeLimit: {error}"
        );
        assert!(
            error.to_string().contains("превысил"),
            "ошибка должна называть превышение размера: {error}"
        );
    }

    #[tokio::test]
    async fn fetch_sync_entries_rejects_empty_hash() {
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(json!({"mods/a.jar": "", "mods/b.jar": "   "}).to_string())
            .create_async()
            .await;

        let ctx = api_context(&server).await;
        let error = fetch_sync_entries(&ctx.client, &ctx.server_url, "Cordelia")
            .await
            .expect_err("пустой хеш должен отклоняться");

        assert!(
            error.to_string().contains("пустой хеш"),
            "ошибка должна называть пустой хеш: {error}"
        );
    }
}
