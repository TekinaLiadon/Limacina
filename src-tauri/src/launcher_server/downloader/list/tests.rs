use super::super::auth::reset_auth_client_cache;
use super::*;
use crate::launcher_server::downloader::test_support::{api_context, mock_sync_page};
use crate::utils::http::MAX_JSON_BODY_BYTES;
use crate::utils::step_events::test_capture::{assert_launch_failed, assert_launch_finished};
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
    assert_launch_finished("sync.list");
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
    assert_launch_finished("sync.list");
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
    assert_launch_failed("sync.list");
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
    let padding = "a".repeat(MAX_JSON_BODY_BYTES as usize);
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
