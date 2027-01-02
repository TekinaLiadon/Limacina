use super::*;
use mockito::{Matcher, Server};
use serde_json::json;

fn auth_payload() -> serde_json::Value {
    json!({
        "tokens": { "access_token": "access-1", "refresh_token": "refresh-1" },
        "profile": { "uuid": "uuid-1", "username": "Cordelia" }
    })
}

#[tokio::test]
async fn login_sends_credentials_and_parses_auth_data() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("POST", "/v1/common/auth/login")
        .match_body(Matcher::PartialJsonString(
            json!({"username": "Cordelia", "password": "secret"}).to_string(),
        ))
        .with_status(200)
        .with_body(auth_payload().to_string())
        .create_async()
        .await;

    let data = login(&server.url(), "Cordelia", "secret")
        .await
        .expect("логин");

    assert_eq!(data.tokens.access_token, "access-1");
    assert_eq!(data.tokens.refresh_token, "refresh-1");
    assert_eq!(data.uuid(), "uuid-1");
    assert_eq!(data.username("fallback"), "Cordelia");
    mock.assert_async().await;
}

#[tokio::test]
async fn login_sends_launcher_id_header() {
    crate::utils::install_id::override_install_id_for_tests("test-install-id");

    let mut server = Server::new_async().await;
    let mock = server
        .mock("POST", "/v1/common/auth/login")
        .match_header("x-launcher-id", "test-install-id")
        .with_status(200)
        .with_body(auth_payload().to_string())
        .create_async()
        .await;

    login(&server.url(), "Cordelia", "secret")
        .await
        .expect("логин");

    mock.assert_async().await;
}

#[tokio::test]
async fn login_error_returns_server_message() {
    let mut server = Server::new_async().await;
    server
        .mock("POST", "/v1/common/auth/login")
        .with_status(401)
        .with_body(json!({"message": "Неверный пароль"}).to_string())
        .create_async()
        .await;

    let error = login(&server.url(), "Cordelia", "wrong")
        .await
        .expect_err("должна быть ошибка");
    assert!(error.to_string().contains("Неверный пароль"), "{}", error);
}

#[tokio::test]
async fn refresh_sends_refresh_token_and_parses_auth_data() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("POST", "/v1/common/auth/refresh")
        .match_body(Matcher::JsonString(
            json!({"refresh_token": "refresh-1"}).to_string(),
        ))
        .with_status(200)
        .with_body(auth_payload().to_string())
        .create_async()
        .await;

    let data = refresh(&server.url(), "refresh-1")
        .await
        .expect("обновление сессии");

    assert_eq!(data.tokens.access_token, "access-1");
    mock.assert_async().await;
}

#[tokio::test]
async fn register_parses_auth_data() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("POST", "/v1/common/auth/registration")
        .match_body(Matcher::PartialJsonString(
            json!({"username": "NewUser", "password": "pass"}).to_string(),
        ))
        .with_status(200)
        .with_body(auth_payload().to_string())
        .create_async()
        .await;

    let data = register(&server.url(), "NewUser", "pass")
        .await
        .expect("регистрация");

    assert_eq!(data.username("fallback"), "Cordelia");
    mock.assert_async().await;
}

#[tokio::test]
async fn change_password_sends_bearer_and_passwords() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("PATCH", "/v1/common/auth/password")
        .match_header("authorization", "Bearer access-1")
        .match_body(Matcher::PartialJsonString(
            json!({"old_password": "old-pass", "new_password": "new-pass"}).to_string(),
        ))
        .with_status(200)
        .with_body(auth_payload().to_string())
        .create_async()
        .await;

    let data = change_password(&server.url(), "access-1", "old-pass", "new-pass")
        .await
        .expect("смена пароля");

    assert_eq!(data.tokens.access_token, "access-1");
    mock.assert_async().await;
}

#[tokio::test]
async fn invalidate_error_propagates_status() {
    let mut server = Server::new_async().await;
    server
        .mock("POST", "/v1/common/auth/invalidate")
        .with_status(500)
        .with_body("boom")
        .create_async()
        .await;

    let error = invalidate(&server.url(), "refresh-1")
        .await
        .expect_err("должна быть ошибка");
    assert!(error.to_string().contains("500"), "{}", error);
}

#[tokio::test]
async fn invalidate_error_bounds_reflected_body() {
    let mut server = Server::new_async().await;
    let padding = "y".repeat(4096);
    server
        .mock("POST", "/v1/common/auth/invalidate")
        .with_status(500)
        .with_body(format!("refresh_token=leaked-{padding}"))
        .create_async()
        .await;

    let error = invalidate(&server.url(), "refresh-1")
        .await
        .expect_err("должна быть ошибка");
    let rendered = format!("{error:#}");

    assert!(
        !rendered.contains(&padding),
        "тело ответа не должно попадать в ошибку целиком: {rendered}"
    );
    assert!(
        rendered.contains("leaked-"),
        "начало тела должно сохраняться для понятности: {rendered}"
    );
}

#[test]
fn auth_tokens_debug_masks_tokens() {
    let tokens = AuthTokens {
        access_token: "access-secret-value".to_string(),
        refresh_token: "refresh-secret-value".to_string(),
    };

    let rendered = format!("{tokens:?}");

    assert!(
        rendered.contains("[redacted]"),
        "токены должны маскироваться: {rendered}"
    );
    assert!(
        !rendered.contains("access-secret-value"),
        "access_token не должен попадать в Debug: {rendered}"
    );
    assert!(
        !rendered.contains("refresh-secret-value"),
        "refresh_token не должен попадать в Debug: {rendered}"
    );
}

#[test]
fn auth_data_debug_masks_tokens_but_keeps_profile() {
    let data = AuthData {
        tokens: AuthTokens {
            access_token: "access-secret-value".to_string(),
            refresh_token: "refresh-secret-value".to_string(),
        },
        profile: Some(AuthProfile {
            uuid: "uuid-1".to_string(),
            username: "Steve".to_string(),
        }),
        uuid: None,
        username: None,
        role: None,
    };

    let rendered = format!("{data:?}");

    assert!(
        !rendered.contains("access-secret-value"),
        "access_token не должен попадать в Debug: {rendered}"
    );
    assert!(
        !rendered.contains("refresh-secret-value"),
        "refresh_token не должен попадать в Debug: {rendered}"
    );
    assert!(
        rendered.contains("Steve"),
        "профиль не секретен и остаётся в Debug: {rendered}"
    );
}
