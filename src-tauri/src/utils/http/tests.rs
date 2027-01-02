use super::*;

use super::{
    bounded_error_body, fetch_hash_map, http_client, read_body_capped, read_json_capped,
    request_json, require_success, send_launcher_server, send_launcher_server_labeled,
};
use crate::utils::errors::LauncherError;
use mockito::Server;
use serde::Deserialize;
use std::collections::HashMap;

async fn fetch_test_hash_map(
    url: &str,
    max_bytes: u64,
) -> anyhow::Result<(HashMap<String, String>, Option<u64>)> {
    fetch_hash_map(
        http_client(),
        url,
        max_bytes,
        || "Не удалось отправить запрос на список".to_string(),
        |status, body| format!("Сервер вернул {status} при запросе списка: {body}"),
        |error| anyhow::Error::new(error).context("Не удалось разобрать список"),
    )
    .await
}

#[tokio::test]
async fn launcher_server_429_registers_retry_after_pause() {
    let _guard = crate::test_support::lock_launcher_rate_limit_tests().await;
    crate::utils::launcher_rate_limit::clear_pause_for_tests();

    let mut server = Server::new_async().await;
    server
        .mock("GET", "/v1/launcher/files/list")
        .with_status(429)
        .with_header("retry-after", "2")
        .with_body("rate limited")
        .create_async()
        .await;

    let response =
        send_launcher_server(http_client().get(format!("{}/v1/launcher/files/list", server.url())))
            .await
            .expect("ответ с 429 получен");
    assert_eq!(response.status().as_u16(), 429);

    let paused = crate::utils::launcher_rate_limit::paused_seconds_for_tests();
    crate::utils::launcher_rate_limit::clear_pause_for_tests();

    assert!(
        matches!(paused, Some(seconds) if (1..=2).contains(&seconds)),
        "429 с Retry-After обязан приостановить следующие запросы: {paused:?}"
    );
}

#[tokio::test]
async fn launcher_server_non_429_does_not_pause() {
    let _guard = crate::test_support::lock_launcher_rate_limit_tests().await;
    crate::utils::launcher_rate_limit::clear_pause_for_tests();

    let mut server = Server::new_async().await;
    server
        .mock("GET", "/v1/launcher/files/list")
        .with_status(500)
        .with_header("retry-after", "30")
        .with_body("boom")
        .create_async()
        .await;

    let response =
        send_launcher_server(http_client().get(format!("{}/v1/launcher/files/list", server.url())))
            .await
            .expect("ответ получен");
    assert_eq!(response.status().as_u16(), 500);

    let paused = crate::utils::launcher_rate_limit::paused_seconds_for_tests();

    assert_eq!(
        paused, None,
        "не-429 ответ не должен вводить паузу: {paused:?}"
    );
}

#[derive(Debug, Deserialize, PartialEq)]
struct Payload {
    value: u32,
}

#[tokio::test]
async fn request_json_parses_success_body() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/data")
        .with_status(200)
        .with_body(r#"{"value": 7}"#)
        .create_async()
        .await;

    let payload: Payload = request_json(
        http_client().get(format!("{}/data", server.url())),
        "Не удалось подключиться",
        "Не удалось разобрать ответ",
    )
    .await
    .expect("успешный JSON разбирается");

    assert_eq!(payload, Payload { value: 7 });
}

#[tokio::test]
async fn request_json_reports_connect_failure_with_context() {
    let error = request_json::<Payload>(
        http_client().get("http://127.0.0.1:1/data"),
        "Не удалось подключиться",
        "Не удалось разобрать ответ",
    )
    .await
    .expect_err("недоступный сервер должен давать ошибку");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::Http(_))
        ),
        "ожидается Http: {error:#}"
    );
    assert!(
        error.to_string().contains("Не удалось подключиться"),
        "ошибка должна нести connect-контекст: {error}"
    );
}

#[tokio::test]
async fn request_json_propagates_http_status() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/data")
        .with_status(503)
        .with_body(r#"{"message": "техработы"}"#)
        .create_async()
        .await;

    let error = request_json::<Payload>(
        http_client().get(format!("{}/data", server.url())),
        "Не удалось подключиться",
        "Не удалось разобрать ответ",
    )
    .await
    .expect_err("некорректный статус должен давать ошибку");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::HttpStatus { status: 503, .. })
        ),
        "ожидается HttpStatus 503: {error:#}"
    );
    assert!(
        error.to_string().contains("техработы"),
        "ошибка должна нести сообщение сервера: {error}"
    );
}

#[tokio::test]
async fn request_json_reports_parse_failure_with_context() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/data")
        .with_status(200)
        .with_body("не json")
        .create_async()
        .await;

    let error = request_json::<Payload>(
        http_client().get(format!("{}/data", server.url())),
        "Не удалось подключиться",
        "Не удалось разобрать ответ",
    )
    .await
    .expect_err("некорректный JSON должен давать ошибку");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::Http(_))
        ),
        "ожидается Http: {error:#}"
    );
    assert!(
        error.to_string().contains("Не удалось разобрать ответ"),
        "ошибка должна нести parse-контекст: {error}"
    );
}

#[test]
fn bounded_error_body_keeps_short_text() {
    assert_eq!(bounded_error_body("boom"), "boom");
    assert_eq!(bounded_error_body("  boom  \n"), "boom");
}

#[test]
fn bounded_error_body_truncates_long_text() {
    let text = "ж".repeat(1000);
    let bounded = bounded_error_body(&text);
    assert_eq!(bounded.chars().count(), 257, "256 символов плюс многоточие");
    assert!(bounded.starts_with("ж"));
    assert!(bounded.ends_with('…'));
    assert!(!bounded.contains(&text), "тело не должно попадать целиком");
}

async fn get_error(status: usize, body: String) -> anyhow::Error {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/")
        .with_status(status)
        .with_body(body)
        .create_async()
        .await;

    let response = http_client().get(server.url()).send().await.expect("ответ");
    require_success(response)
        .await
        .expect_err("неуспешный статус должен давать ошибку")
}

#[tokio::test]
async fn require_success_bounds_reflected_body() {
    let padding = "x".repeat(4096);
    let error = get_error(502, format!("refresh_token=leaked-{padding}")).await;
    let message = error.to_string();

    assert!(
        !message.contains(&padding),
        "тело ответа не должно попадать в ошибку целиком: {message}"
    );
    assert!(
        message.contains("refresh_token=leaked-"),
        "начало тела должно сохраняться для понятности: {message}"
    );
}

#[tokio::test]
async fn require_success_bounds_long_server_message() {
    let message = "м".repeat(4096);
    let error = get_error(500, serde_json::json!({ "message": message }).to_string()).await;
    let rendered = error.to_string();

    assert!(
        !rendered.contains(&message),
        "серверное сообщение не должно попадать в ошибку целиком: {rendered}"
    );
    assert!(
        rendered.chars().count() < 300,
        "сообщение должно быть ограничено: {rendered}"
    );
}

#[tokio::test]
async fn require_success_keeps_short_server_message() {
    let error = get_error(
        404,
        serde_json::json!({ "message": "Ничего не найдено" }).to_string(),
    )
    .await;

    assert_eq!(error.to_string(), "Ничего не найдено");
}

#[tokio::test]
async fn read_body_capped_accepts_body_at_limit() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/at-limit")
        .with_status(200)
        .with_body("x".repeat(1024))
        .create_async()
        .await;

    let response = http_client()
        .get(format!("{}/at-limit", server.url()))
        .send()
        .await
        .expect("ответ");
    let body = read_body_capped(response, &server.url(), 1024)
        .await
        .expect("тело ровно на лимите читается");

    assert_eq!(body.len(), 1024);
}

#[tokio::test]
async fn read_body_capped_rejects_oversized_body() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/over-limit")
        .with_status(200)
        .with_body("x".repeat(4096))
        .create_async()
        .await;

    let response = http_client()
        .get(format!("{}/over-limit", server.url()))
        .send()
        .await
        .expect("ответ");
    let error = read_body_capped(response, &server.url(), 1024)
        .await
        .expect_err("тело сверх лимита должно отклоняться");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::SizeLimit(_))
        ),
        "ожидался SizeLimit: {error}"
    );
    assert!(
        error.to_string().contains("ожидалось не более 1024"),
        "ошибка должна называть лимит: {error}"
    );
}

#[tokio::test]
async fn require_success_preserves_status_for_oversized_error_body() {
    let padding = "x".repeat(128 * 1024);
    let error = get_error(401, format!("token expired {padding}")).await;

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::HttpStatus { status: 401, .. })
        ),
        "классификация статуса должна сохраниться, чтобы работал retry 401: {error}"
    );
    let rendered = error.to_string();
    assert!(
        !rendered.contains(&padding),
        "тело сверх лимита не должно попадать в сообщение целиком"
    );
    assert!(
        rendered.contains("не прочитано"),
        "ошибка должна называть причину непрочитанного тела: {rendered}"
    );
}

#[tokio::test]
async fn read_json_capped_rejects_oversized_body_with_size_limit() {
    let mut server = Server::new_async().await;
    let padding = "x".repeat(4096);
    server
        .mock("GET", "/capped-json-over")
        .with_status(200)
        .with_body(format!(r#"{{"value":1,"padding":"{padding}"}}"#))
        .create_async()
        .await;

    let response = http_client()
        .get(format!("{}/capped-json-over", server.url()))
        .send()
        .await
        .expect("ответ");
    let error =
        read_json_capped::<Payload>(response, &server.url(), 1024, "Не удалось разобрать ответ")
            .await
            .expect_err("тело сверх лимита должно отклоняться, а не буферизоваться целиком");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::SizeLimit(_))
        ),
        "ожидался SizeLimit в цепочке ошибок: {error:#}"
    );
}

#[tokio::test]
async fn read_json_capped_parses_body_within_limit() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/capped-json-ok")
        .with_status(200)
        .with_body(r#"{"value": 7}"#)
        .create_async()
        .await;

    let response = http_client()
        .get(format!("{}/capped-json-ok", server.url()))
        .send()
        .await
        .expect("ответ");
    let payload: Payload =
        read_json_capped(response, &server.url(), 1024, "Не удалось разобрать ответ")
            .await
            .expect("тело в пределах лимита разбирается");

    assert_eq!(payload, Payload { value: 7 });
}

#[tokio::test]
async fn send_launcher_server_labeled_returns_success_response() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/labeled")
        .with_status(202)
        .with_body("ok")
        .create_async()
        .await;

    let response = send_launcher_server_labeled(
        http_client().get(format!("{}/labeled", server.url())),
        || "Не удалось отправить запрос".to_string(),
    )
    .await
    .expect("ответ должен вернуться");

    assert_eq!(response.status().as_u16(), 202);
}

#[tokio::test]
async fn send_launcher_server_labeled_wraps_connect_error_with_context() {
    let error =
        send_launcher_server_labeled(http_client().get("http://127.0.0.1:1/labeled"), || {
            "Не удалось подключиться к серверу".to_string()
        })
        .await
        .expect_err("недоступный сервер должен давать ошибку");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::LauncherServer(_))
        ),
        "ожидается LauncherServer: {error:#}"
    );
    assert!(
        error
            .to_string()
            .contains("Не удалось подключиться к серверу: "),
        "ошибка должна нести контекст: {error}"
    );
}

#[tokio::test]
async fn fetch_hash_map_parses_entries_and_total_header() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/hashes")
        .with_status(200)
        .with_header("x-total-count", "5")
        .with_body(r#"{"mods/a.jar":"hash-a"}"#)
        .create_async()
        .await;

    let (list, total) = fetch_test_hash_map(&format!("{}/hashes", server.url()), 1024)
        .await
        .expect("список хешей должен разбираться");

    assert_eq!(list.get("mods/a.jar").map(String::as_str), Some("hash-a"));
    assert_eq!(total, Some(5));
}

#[tokio::test]
async fn fetch_hash_map_reports_status_with_closure_message() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/hashes")
        .with_status(503)
        .with_body("boom")
        .create_async()
        .await;

    let error = fetch_test_hash_map(&format!("{}/hashes", server.url()), 1024)
        .await
        .expect_err("неуспешный статус должен быть ошибкой");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::HttpStatus { status: 503, message })
                if message.starts_with("Сервер вернул 503 ") && message.ends_with(": boom")
        ),
        "ожидается HttpStatus с сообщением из замыкания: {error:#}"
    );
}

#[tokio::test]
async fn fetch_hash_map_rejects_oversized_body() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/hashes")
        .with_status(200)
        .with_body("x".repeat(2048))
        .create_async()
        .await;

    let error = fetch_test_hash_map(&format!("{}/hashes", server.url()), 1024)
        .await
        .expect_err("тело сверх лимита должно отклоняться");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::SizeLimit(_))
        ),
        "ожидался SizeLimit: {error:#}"
    );
}

#[tokio::test]
async fn fetch_hash_map_reports_parse_error_with_closure_context() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/hashes")
        .with_status(200)
        .with_body("not json")
        .create_async()
        .await;

    let error = fetch_test_hash_map(&format!("{}/hashes", server.url()), 1024)
        .await
        .expect_err("некорректный JSON должен отклоняться");

    assert!(
        error.to_string().contains("Не удалось разобрать список"),
        "ошибка должна нести контекст разбора: {error}"
    );
}

#[cfg(test)]
mod client_defaults_tests {
    use std::time::{Duration, Instant};

    use super::{base_client_builder, http_client};
    use mockito::{Matcher, Server};

    #[test]
    fn base_client_builder_configures_total_deadline() {
        let client = base_client_builder().build().expect("общий клиент");
        let debug = format!("{client:?}");
        assert!(
            debug.contains("TotalTimeout"),
            "у общего клиента должен быть общий таймаут: {debug}"
        );
    }

    #[tokio::test]
    async fn http_client_sends_user_agent() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("GET", "/user-agent")
            .match_header(
                "user-agent",
                Matcher::Regex("^TekinaLiadon/Limacina/.*".to_string()),
            )
            .with_status(200)
            .create_async()
            .await;

        http_client()
            .get(format!("{}/user-agent", server.url()))
            .send()
            .await
            .expect("запрос к серверу");

        mock.assert_async().await;
    }

    #[tokio::test]
    async fn slow_body_times_out_by_total_deadline() {
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/slow-body")
            .with_status(200)
            .with_chunked_body(|writer| {
                writer.write_all(b"partial")?;
                std::thread::sleep(Duration::from_secs(2));
                Ok(())
            })
            .create_async()
            .await;

        let client = base_client_builder()
            .read_timeout(Duration::from_secs(10))
            .timeout(Duration::from_millis(300))
            .build()
            .expect("клиент с коротким общим таймаутом");

        let started = Instant::now();
        let response = client
            .get(format!("{}/slow-body", server.url()))
            .send()
            .await
            .expect("заголовки приходят без паузы");
        let result = response.text().await;
        let elapsed = started.elapsed();

        let error = result.expect_err("недописанное тело должно обрываться по общему таймауту");
        assert!(error.is_timeout(), "ошибка должна быть таймаутом: {error}");
        assert!(
            elapsed < Duration::from_secs(1),
            "общий таймаут должен сработать раньше read_timeout и паузы сервера: {elapsed:?}"
        );
    }
}

#[test]
fn max_json_body_bytes_is_sixteen_mebibytes() {
    assert_eq!(MAX_JSON_BODY_BYTES, 16 * 1024 * 1024);
}

#[test]
fn retry_after_seconds_parses_header_values() {
    let mut headers = reqwest::header::HeaderMap::new();
    assert_eq!(retry_after_seconds(&headers), None);
    for (value, expected) in [(" 29 ", Some(29)), ("0", Some(0)), ("9999", Some(9999))] {
        headers.insert(
            reqwest::header::RETRY_AFTER,
            reqwest::header::HeaderValue::from_static(value),
        );
        assert_eq!(
            retry_after_seconds(&headers),
            expected,
            "значение {value:?}"
        );
    }
    for value in ["abc", "-1", ""] {
        headers.insert(
            reqwest::header::RETRY_AFTER,
            reqwest::header::HeaderValue::from_static(value),
        );
        assert_eq!(retry_after_seconds(&headers), None, "значение {value:?}");
    }
}
