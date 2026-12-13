pub mod storage;

use anyhow::{Context, Result};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use uuid::{Builder, Variant, Version};

use crate::{
    log_info,
    utils::errors::LauncherError,
    utils::http::{bounded_error_body, http_client, request_json, with_launcher_id},
};

#[derive(Deserialize, Serialize, Clone)]
pub struct AuthTokens {
    pub access_token: String,
    pub refresh_token: String,
}

impl std::fmt::Debug for AuthTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthTokens")
            .field("access_token", &"[redacted]")
            .field("refresh_token", &"[redacted]")
            .finish()
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AuthProfile {
    pub uuid: String,
    pub username: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct AuthData {
    pub tokens: AuthTokens,
    #[serde(default)]
    pub profile: Option<AuthProfile>,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
}

impl std::fmt::Debug for AuthData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthData")
            .field("tokens", &self.tokens)
            .field("profile", &self.profile)
            .field("uuid", &self.uuid)
            .field("username", &self.username)
            .field("role", &self.role)
            .finish()
    }
}

impl AuthData {
    pub fn uuid(&self) -> String {
        self.profile
            .as_ref()
            .map(|p| p.uuid.clone())
            .or_else(|| self.uuid.clone())
            .unwrap_or_default()
    }

    pub fn username(&self, fallback: &str) -> String {
        self.profile
            .as_ref()
            .map(|p| p.username.clone())
            .or_else(|| self.username.clone())
            .unwrap_or_else(|| fallback.to_string())
    }
}

#[derive(serde::Serialize)]
struct AuthLoginRequest {
    username: String,
    password: String,
}

#[derive(serde::Serialize)]
struct AuthRefreshRequest {
    refresh_token: String,
}

#[derive(serde::Serialize)]
struct AuthInvalidateRequest {
    refresh_token: String,
}

#[derive(serde::Serialize)]
struct AuthChangePasswordRequest {
    old_password: String,
    new_password: String,
}

pub const OFFLINE_ACCESS_TOKEN: &str = "0";

pub fn generate_offline_uuid(nickname: &str) -> String {
    log_info!("Генерация офлайн-uuid");
    let data = format!("OfflinePlayer:{}", nickname);

    let hash = Md5::digest(data.as_bytes());

    let mut builder = Builder::from_bytes(hash.into());

    builder
        .set_variant(Variant::RFC4122)
        .set_version(Version::Md5);

    builder.into_uuid().to_string().replace("-", "")
}

pub fn offline(username: &str) -> AuthData {
    AuthData {
        tokens: AuthTokens {
            access_token: OFFLINE_ACCESS_TOKEN.to_string(),
            refresh_token: String::new(),
        },
        profile: None,
        uuid: Some(generate_offline_uuid(username)),
        username: Some(username.to_string()),
        role: None,
    }
}

async fn auth_request(request: reqwest::RequestBuilder, parse_context: &str) -> Result<AuthData> {
    LauncherError::classify(
        request_json(
            with_launcher_id(request),
            "Не удалось подключиться к серверу авторизации",
            parse_context,
        )
        .await,
        LauncherError::AuthServer,
    )
}

async fn credentials_auth_request(
    server_url: &str,
    endpoint: &str,
    username: &str,
    password: &str,
) -> Result<AuthData> {
    let body = AuthLoginRequest {
        username: username.to_string(),
        password: password.to_string(),
    };
    auth_request(
        http_client()
            .post(format!("{server_url}/v1/common/auth/{endpoint}"))
            .json(&body),
        "Не удалось распарсить ответ авторизации",
    )
    .await
}

pub async fn register(server_url: &str, username: &str, password: &str) -> Result<AuthData> {
    credentials_auth_request(server_url, "registration", username, password).await
}

pub async fn change_password(
    server_url: &str,
    access_token: &str,
    old_password: &str,
    new_password: &str,
) -> Result<AuthData> {
    let body = AuthChangePasswordRequest {
        old_password: old_password.to_string(),
        new_password: new_password.to_string(),
    };
    auth_request(
        http_client()
            .patch(format!("{}/v1/common/auth/password", server_url))
            .bearer_auth(access_token)
            .json(&body),
        "Не удалось распарсить ответ смены пароля",
    )
    .await
}

pub async fn login(server_url: &str, username: &str, password: &str) -> Result<AuthData> {
    credentials_auth_request(server_url, "login", username, password).await
}

pub async fn refresh(server_url: &str, refresh_token: &str) -> Result<AuthData> {
    let url = format!("{}/v1/common/auth/refresh", server_url);
    let body = AuthRefreshRequest {
        refresh_token: refresh_token.to_string(),
    };

    request_json(
        with_launcher_id(http_client().post(&url).json(&body)),
        "Не удалось подключиться к серверу авторизации",
        "Не удалось распарсить ответ авторизации",
    )
    .await
}

pub async fn invalidate(server_url: &str, refresh_token: &str) -> Result<()> {
    let url = format!("{}/v1/common/auth/invalidate", server_url);

    let client = crate::utils::http::http_client();
    let body = AuthInvalidateRequest {
        refresh_token: refresh_token.to_string(),
    };

    let result = async {
        let response = crate::utils::http::send_launcher_server(with_launcher_id(
            client.post(&url).json(&body),
        ))
        .await
        .context("Не удалось подключиться к серверу авторизации")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = crate::utils::http::read_error_body_text(response, &url).await;
            anyhow::bail!(
                "Сервер авторизации вернул {} при инвалидации токена: {}",
                status,
                bounded_error_body(&body)
            );
        }

        Ok(())
    }
    .await;

    LauncherError::classify(result, LauncherError::AuthServer)
}

#[cfg(test)]
mod auth_http_tests {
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
}
