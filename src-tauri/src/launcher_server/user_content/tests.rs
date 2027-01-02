use super::*;
use crate::auth::storage;
use crate::commands::auth::wipe_project_credentials;
use crate::state::dto::{ProjectConfig, SessionTokens};
use crate::test_support::{rotation_payload, seed_online_project, MockEnv};
use mockito::{Matcher, Server};

fn state_with(server_url: &str) -> Mutex<GlobalState> {
    Mutex::new(GlobalState {
        project_config: ProjectConfig {
            server_url: Some(server_url.to_string()),
            ..ProjectConfig::default()
        },
        session: Some(SessionTokens {
            access_token: "token-1".to_string(),
            uuid: "uuid-1".to_string(),
            username: "Cordelia".to_string(),
            project_name: "Proj".to_string(),
        }),
        ..GlobalState::default()
    })
}

async fn connect_error_message<T: std::fmt::Debug>(
    result: impl std::future::Future<Output = anyhow::Result<T>>,
) -> String {
    let error = result
        .await
        .expect_err("недоступный сервер должен вернуть ошибку");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::LauncherServer(_))
        ),
        "ожидается LauncherServer: {error:#}"
    );
    error.to_string()
}

#[tokio::test]
async fn delete_skin_sends_delete_request() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("DELETE", "/v1/common/content/skins/42")
        .match_header("authorization", "Bearer token-1")
        .with_status(200)
        .create_async()
        .await;

    let state = state_with(&server.url());
    delete_skin(&state, 42)
        .await
        .expect("удаление скина должно пройти");

    mock.assert_async().await;
}

#[tokio::test]
async fn delete_model_sends_delete_request() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("DELETE", "/v1/common/content/models/7")
        .match_header("authorization", "Bearer token-1")
        .with_status(200)
        .create_async()
        .await;

    let state = state_with(&server.url());
    delete_model(&state, 7)
        .await
        .expect("удаление модели должно пройти");

    mock.assert_async().await;
}

#[tokio::test]
async fn delete_skin_errors_on_non_success_status() {
    let mut server = Server::new_async().await;
    server
        .mock("DELETE", "/v1/common/content/skins/42")
        .with_status(500)
        .create_async()
        .await;

    let state = state_with(&server.url());
    let result = delete_skin(&state, 42).await;

    assert!(result.is_err(), "не-2xx ответ должен вернуть ошибку");
}

#[tokio::test]
async fn list_skins_and_models_parse_items() {
    let mut server = Server::new_async().await;
    let items = serde_json::json!([
        {"id": 3, "url": "https://cdn.example.com/skin.png", "model": "slim", "active": true}
    ])
    .to_string();
    let skins = server
        .mock("GET", "/v1/common/content/skins/uuid-1")
        .match_header("authorization", "Bearer token-1")
        .with_status(200)
        .with_body(items.clone())
        .create_async()
        .await;
    let models = server
        .mock("GET", "/v1/common/content/models/uuid-1")
        .match_header("authorization", "Bearer token-1")
        .with_status(200)
        .with_body(items)
        .create_async()
        .await;

    let state = state_with(&server.url());
    let skins_list = list_skins(&state, "uuid-1".to_string())
        .await
        .expect("список скинов");
    let models_list = list_models(&state, "uuid-1".to_string())
        .await
        .expect("список моделей");

    assert_eq!(skins_list.len(), 1);
    assert_eq!(skins_list[0].id, Some(3));
    assert_eq!(skins_list[0].model.as_deref(), Some("slim"));
    assert!(skins_list[0].active);
    assert_eq!(models_list.len(), 1);

    skins.assert_async().await;
    models.assert_async().await;
}

#[tokio::test]
async fn list_errors_on_unparseable_body() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/v1/common/content/skins/uuid-1")
        .with_status(200)
        .with_body("not json")
        .create_async()
        .await;

    let state = state_with(&server.url());
    let result = list_skins(&state, "uuid-1".to_string()).await;

    assert!(result.is_err(), "нечитаемый ответ должен вернуть ошибку");
}

#[tokio::test]
async fn set_active_skin_sends_patch_with_id() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("PATCH", "/v1/common/content/skins/active")
        .match_header("authorization", "Bearer token-1")
        .with_status(200)
        .create_async()
        .await;

    let state = state_with(&server.url());
    set_active_skin(&state, 9)
        .await
        .expect("активация скина должна пройти");

    mock.assert_async().await;
}

#[tokio::test]
async fn upload_skin_sends_multipart_with_model_query() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("POST", "/v1/common/content/skins")
        .match_query(mockito::Matcher::UrlEncoded(
            "model".to_string(),
            "slim".to_string(),
        ))
        .with_status(200)
        .with_body(
            serde_json::json!({"id": 1, "url": "https://cdn.example.com/skin.png"}).to_string(),
        )
        .create_async()
        .await;

    let state = state_with(&server.url());
    let item = upload_skin(&state, b"png-bytes".to_vec(), Some("slim"))
        .await
        .expect("загрузка скина");

    assert_eq!(item.id, Some(1));
    mock.assert_async().await;
}

#[tokio::test]
async fn upload_model_sends_multipart_without_query() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("POST", "/v1/common/content/models")
        .match_query(mockito::Matcher::Missing)
        .with_status(200)
        .with_body(serde_json::json!({"id": 5, "url": "https://cdn.example.com/model"}).to_string())
        .create_async()
        .await;

    let state = state_with(&server.url());
    let item = upload_model(&state, "model content".to_string())
        .await
        .expect("загрузка модели");

    assert_eq!(item.id, Some(5));
    mock.assert_async().await;
}

#[tokio::test]
async fn upload_skin_reports_parse_error_context() {
    let mut server = Server::new_async().await;
    server
        .mock("POST", "/v1/common/content/skins")
        .with_status(200)
        .with_body("not json")
        .create_async()
        .await;

    let state = state_with(&server.url());
    let error = upload_skin(&state, b"png-bytes".to_vec(), None)
        .await
        .expect_err("нечитаемый ответ должен вернуть ошибку");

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
            .contains("Не удалось распарсить ответ загрузки скина"),
        "ошибка должна нести контекст разбора: {error}"
    );
}

#[tokio::test]
async fn upload_model_reports_connect_error_context() {
    let state = state_with("http://127.0.0.1:1");
    let message = connect_error_message(upload_model(&state, "model content".to_string())).await;

    assert!(
        message.contains("Не удалось загрузить модель: "),
        "ошибка должна нести контекст отправки: {message}"
    );
}

#[tokio::test]
async fn delete_skin_reports_connect_error_context() {
    let state = state_with("http://127.0.0.1:1");
    let message = connect_error_message(delete_skin(&state, 42)).await;

    assert!(
        message.contains("Не удалось подключиться к серверу: "),
        "ошибка должна нести контекст подключения: {message}"
    );
}

#[tokio::test]
async fn set_active_skin_errors_on_non_success_status() {
    let mut server = Server::new_async().await;
    server
        .mock("PATCH", "/v1/common/content/skins/active")
        .with_status(500)
        .with_body("boom")
        .create_async()
        .await;

    let state = state_with(&server.url());
    let error = set_active_skin(&state, 9)
        .await
        .expect_err("не-2xx ответ должен вернуть ошибку");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::LauncherServer(_))
        ),
        "ожидается LauncherServer: {error:#}"
    );
    assert!(
        error.to_string().contains("boom"),
        "ошибка должна нести сообщение сервера: {error}"
    );
}

#[tokio::test]
async fn list_rejects_unsafe_uuid_without_any_request() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("GET", mockito::Matcher::Any)
        .expect(0)
        .create_async()
        .await;

    let state = state_with(&server.url());
    for uuid in ["../launcher/config", "x?y=1", "a/b", "%2Fadmin", " ", ""] {
        let error = list_skins(&state, uuid.to_string())
            .await
            .expect_err("небезопасный uuid должен отклоняться");
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::InvalidInput(_))
            ),
            "ожидается InvalidInput для {uuid:?}: {error:#}"
        );
    }

    let models = list_models(&state, "../launcher/config".to_string()).await;
    assert!(
        models.is_err(),
        "list_models тоже должен отклонять небезопасный uuid"
    );

    mock.assert_async().await;
}

#[tokio::test]
async fn list_skins_retries_after_401_with_rotated_token() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("user_content_auth_retry").await;

    let items = serde_json::json!([
        {"id": 3, "url": "https://cdn.example.com/skin.png", "active": true}
    ])
    .to_string();

    let expired = server
        .mock("GET", "/v1/common/content/skins/uuid-1")
        .match_header("authorization", "Bearer token-1")
        .with_status(401)
        .with_body("expired")
        .create_async()
        .await;
    let refresh_mock = server
        .mock("POST", "/v1/common/auth/refresh")
        .match_body(Matcher::PartialJsonString(
            serde_json::json!({"refresh_token": "tok-old"}).to_string(),
        ))
        .with_status(200)
        .with_body(rotation_payload("access-2", "tok-new"))
        .create_async()
        .await;
    let rotated = server
        .mock("GET", "/v1/common/content/skins/uuid-1")
        .match_header("authorization", "Bearer access-2")
        .with_status(200)
        .with_body(items)
        .create_async()
        .await;

    seed_online_project("Proj", &server.url()).await;
    storage::save_fallback("Proj", "Cordelia", "refresh_token", "tok-old")
        .expect("сохранение refresh-токена");

    let state = state_with(&server.url());
    let skins = list_skins(&state, "uuid-1".to_string())
        .await
        .expect("список скинов после ротации токена");

    assert_eq!(skins.len(), 1);
    assert_eq!(
        state
            .lock()
            .await
            .session
            .as_ref()
            .expect("сессия")
            .access_token,
        "access-2",
        "токен сессии должен обновиться после ротации"
    );

    expired.assert_async().await;
    refresh_mock.assert_async().await;
    rotated.assert_async().await;

    wipe_project_credentials("Proj", &["Cordelia".to_string()])
        .await
        .expect("очистка хранилища");
}
