use super::*;
use crate::modrinth::client::clear_response_cache_for_tests as clear_cache;
use crate::modrinth::structs::ModrinthProject;
use crate::test_support::MockEnv;
use crate::utils::http::USER_AGENT;
use serde_json::json;

#[tokio::test]
async fn get_project_maps_published_dates() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("modrinth_project_dates").await;
    override_api_base_for_tests(format!("{}/v2", server.url()));
    clear_cache();

    server
        .mock("GET", "/v2/project/AANobbMI")
        .match_query(mockito::Matcher::Any)
        .with_status(200)
        .with_body(
            json!({
                "id": "AANobbMI",
                "project_type": "mod",
                "title": "Sodium",
                "published": "2021-01-03T00:53:34.185936Z",
                "updated": "2026-09-12T22:49:42.621484Z"
            })
            .to_string(),
        )
        .create_async()
        .await;

    let project: ModrinthProject = get_project("AANobbMI").await.expect("проект");
    assert_eq!(
        project.date_created.as_deref(),
        Some("2021-01-03T00:53:34.185936Z")
    );
    assert_eq!(
        project.date_modified.as_deref(),
        Some("2026-09-12T22:49:42.621484Z")
    );
}

#[tokio::test]
async fn schema_invalid_response_is_not_cached() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("modrinth_cache_parse_fail").await;
    override_api_base_for_tests(format!("{}/v2", server.url()));
    clear_cache();

    let mock = server
        .mock("GET", "/v2/project/Broken")
        .match_query(mockito::Matcher::Any)
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body("<html>not json</html>")
        .expect(2)
        .create_async()
        .await;

    assert!(
        get_project("Broken").await.is_err(),
        "html вместо json должен давать ошибку парса"
    );
    assert!(
        get_project("Broken").await.is_err(),
        "повторный вызов не должен попадать в кеш с битым ответом"
    );

    mock.assert_async().await;
}

#[tokio::test]
async fn schema_valid_response_is_cached() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("modrinth_cache_parse_ok").await;
    override_api_base_for_tests(format!("{}/v2", server.url()));
    clear_cache();

    let mock = server
        .mock("GET", "/v2/project/Ok")
        .match_query(mockito::Matcher::Any)
        .with_status(200)
        .with_body(json!({"id": "Ok", "project_type": "mod", "title": "Fine"}).to_string())
        .expect(1)
        .create_async()
        .await;

    get_project("Ok").await.expect("первый вызов");
    let second = get_project("Ok").await.expect("второй вызов из кеша");
    assert_eq!(second.title, "Fine");

    mock.assert_async().await;
}

#[test]
fn user_agent_contains_package_version() {
    assert!(USER_AGENT.contains(env!("CARGO_PKG_VERSION")));
}

#[tokio::test]
async fn metadata_retries_rate_limit_with_retry_after() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("modrinth_retry_after").await;
    override_api_base_for_tests(format!("{}/v2", server.url()));
    clear_cache();

    let limited = server
        .mock("GET", "/v2/project/Rate")
        .match_query(mockito::Matcher::Any)
        .with_status(429)
        .with_header("Retry-After", "1")
        .expect(1)
        .create_async()
        .await;
    server
        .mock("GET", "/v2/project/Rate")
        .match_query(mockito::Matcher::Any)
        .with_status(200)
        .with_body(json!({"id": "Rate", "project_type": "mod", "title": "R"}).to_string())
        .create_async()
        .await;

    let started = std::time::Instant::now();
    let project: ModrinthProject = get_project("Rate").await.expect("ретрай после 429");
    let elapsed = started.elapsed();

    limited.assert_async().await;
    assert_eq!(project.title, "R");
    assert!(
        elapsed >= std::time::Duration::from_millis(900),
        "повтор после 429 должен ждать Retry-After с сервера: {elapsed:?}"
    );
}

#[tokio::test]
async fn metadata_retries_transient_without_header_by_backoff() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("modrinth_retry_backoff").await;
    override_api_base_for_tests(format!("{}/v2", server.url()));
    clear_cache();

    let limited = server
        .mock("GET", "/v2/project/RateQuiet")
        .match_query(mockito::Matcher::Any)
        .with_status(429)
        .expect(1)
        .create_async()
        .await;
    server
        .mock("GET", "/v2/project/RateQuiet")
        .match_query(mockito::Matcher::Any)
        .with_status(200)
        .with_body(json!({"id": "RateQuiet", "project_type": "mod", "title": "Q"}).to_string())
        .create_async()
        .await;

    let started = std::time::Instant::now();
    let project: ModrinthProject = get_project("RateQuiet")
        .await
        .expect("ретрай после 429 без заголовка");
    let elapsed = started.elapsed();

    limited.assert_async().await;
    assert_eq!(project.title, "Q");
    assert!(
        elapsed < std::time::Duration::from_secs(3),
        "без Retry-After используется штатный бэкофф, а не длинное ожидание: {elapsed:?}"
    );
    assert!(
        elapsed >= std::time::Duration::from_millis(300),
        "бэкофф первой попытки не должен быть нулевым: {elapsed:?}"
    );
}

#[tokio::test]
async fn metadata_does_not_retry_permanent_errors() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("modrinth_retry_permanent").await;
    override_api_base_for_tests(format!("{}/v2", server.url()));
    clear_cache();

    let missing = server
        .mock("GET", "/v2/project/Missing")
        .match_query(mockito::Matcher::Any)
        .with_status(404)
        .expect(1)
        .create_async()
        .await;

    let error = get_project("Missing")
        .await
        .expect_err("404 должен возвращать ошибку без ретраев");

    missing.assert_async().await;
    let typed = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<LauncherError>());
    assert!(
        matches!(typed, Some(LauncherError::HttpStatus { status: 404, .. })),
        "404 должен возвращаться как постоянная ошибка HttpStatus без ретраев: {error:?}"
    );
}

#[tokio::test]
async fn get_projects_cache_key_ignores_id_order() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("modrinth_projects_cache_key").await;
    override_api_base_for_tests(format!("{}/v2", server.url()));
    clear_cache();

    let mock = server
        .mock("GET", "/v2/projects")
        .match_query(mockito::Matcher::Any)
        .with_status(200)
        .with_body(
            json!([
                {"id": "A", "project_type": "mod", "title": "Mod A"},
                {"id": "B", "project_type": "mod", "title": "Mod B"}
            ])
            .to_string(),
        )
        .expect(1)
        .create_async()
        .await;

    let first = get_projects(&["A".to_string(), "B".to_string()])
        .await
        .expect("первый запрос");
    let second = get_projects(&["B".to_string(), "A".to_string()])
        .await
        .expect("повтор с другим порядком id должен попасть в кеш");

    mock.assert_async().await;
    assert_eq!(first.len(), 2);
    assert_eq!(second.len(), 2);
}

#[test]
fn cache_keys_isolate_queries_with_special_characters() {
    let with_special = build_cache_key("/search", &[("query", "a&facets=b".to_string())]);
    let split = build_cache_key(
        "/search",
        &[("query", "a".to_string()), ("facets", "b".to_string())],
    );

    assert_ne!(
        with_special, split,
        "значение с &/= не должно давать чужой ключ кеша"
    );
    assert_eq!(
        with_special,
        build_cache_key("/search", &[("query", "a&facets=b".to_string())]),
        "одинаковые запросы дают одинаковый ключ"
    );
}

#[test]
fn response_cache_caps_size_and_drops_expired() {
    clear_cache();
    {
        let mut guard = response_cache_guard().expect("кеш ответов");
        guard.insert(
            "cache-evict-expired".to_string(),
            (std::time::Instant::now() - 2 * CACHE_TTL, json!("old"), 1),
        );
    }
    for i in 0..CACHE_MAX_ENTRIES {
        cache_insert(format!("cache-evict-{i}"), json!(i));
    }

    let guard = response_cache_guard().expect("кеш ответов");
    assert!(
        !guard.contains_key("cache-evict-expired"),
        "просроченная запись должна вытесняться при вставке"
    );
    assert!(
        guard.len() <= CACHE_MAX_ENTRIES,
        "кеш не должен расти неограниченно: {}",
        guard.len()
    );
}

#[test]
fn response_cache_caps_total_byte_budget() {
    clear_cache();

    let oversized = serde_json::Value::String("x".repeat(CACHE_MAX_TOTAL_BYTES + 1));
    cache_insert("cache-oversized".to_string(), oversized);
    {
        let guard = response_cache_guard().expect("кеш ответов");
        assert!(
            !guard.contains_key("cache-oversized"),
            "ответ крупнее всего бюджета не кешируется"
        );
    }

    let entry = serde_json::Value::String("y".repeat(CACHE_MAX_TOTAL_BYTES / 4));
    for i in 0..20 {
        cache_insert(format!("cache-budget-{i}"), entry.clone());
    }

    let guard = response_cache_guard().expect("кеш ответов");
    let total_bytes: usize = guard.values().map(|(_, _, size)| *size).sum();
    assert!(
        total_bytes <= CACHE_MAX_TOTAL_BYTES,
        "суммарный размер кеша {total_bytes} превышает бюджет {CACHE_MAX_TOTAL_BYTES}"
    );
    assert!(
        guard.len() >= 3,
        "бюджет не должен выметать кеш целиком: {}",
        guard.len()
    );
}

#[tokio::test]
async fn send_json_attempt_rejects_oversized_success_body_with_size_limit() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("modrinth_oversized_200").await;
    let padding = "x".repeat(16 * 1024 * 1024 + 1024);
    server
        .mock("GET", "/oversized")
        .match_query(mockito::Matcher::Any)
        .with_status(200)
        .with_body(format!(r#"{{"padding":"{padding}"}}"#))
        .create_async()
        .await;

    let client = crate::utils::http::http_client();
    let (result, retry_after) = send_json_attempt::<serde_json::Value>(
        client.get(format!("{}/oversized", server.url())),
        "Не удалось отправить запрос на Modrinth",
        "Не удалось прочитать ответ Modrinth",
    )
    .await;

    let error = result.expect_err("success-тело сверх 16 МиБ должно отклоняться");
    let typed = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<LauncherError>());
    assert!(
        matches!(typed, Some(LauncherError::SizeLimit(_))),
        "ожидался SizeLimit в цепочке ошибок: {error}"
    );
    assert_eq!(
        retry_after, None,
        "200 без Retry-After не должен планировать повтор"
    );
}
