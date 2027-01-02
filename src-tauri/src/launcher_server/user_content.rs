use crate::launcher_server::with_launcher_session;
use crate::log_info;
use crate::state::dto::GlobalState;
use crate::utils::env_info::ensure_safe_relative_path;
use crate::utils::errors::LauncherError;
use crate::utils::http::{
    request_json, require_success, send_launcher_server_labeled, with_launcher_id,
};
use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UserContentItem {
    pub id: Option<i64>,
    pub url: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<crate::cpm::ModelFormat>,
    #[serde(
        default,
        rename = "createdAt",
        alias = "created_at",
        skip_serializing_if = "Option::is_none"
    )]
    pub created_at: Option<String>,
}

async fn api_get_json<T: serde::de::DeserializeOwned>(url: &str, token: &str) -> Result<T> {
    request_json(
        with_launcher_id(
            crate::utils::http::http_client()
                .get(url)
                .bearer_auth(token),
        ),
        "Не удалось подключиться к серверу",
        "Не удалось распарсить ответ сервера",
    )
    .await
}

async fn upload_multipart(
    url: &str,
    token: &str,
    file_data: Vec<u8>,
    file_name: &str,
    mime: &str,
    send_context: &'static str,
    parse_context: &'static str,
) -> Result<UserContentItem> {
    let part = reqwest::multipart::Part::bytes(file_data)
        .file_name(file_name.to_string())
        .mime_str(mime)
        .map_err(|e| {
            LauncherError::LauncherServer(format!("Не удалось создать multipart part: {e:#}"))
        })?;

    let form = reqwest::multipart::Form::new().part("file", part);

    let client = crate::utils::http::http_client();
    let response = send_launcher_server_labeled(
        with_launcher_id(client.post(url).bearer_auth(token).multipart(form)),
        || send_context.to_string(),
    )
    .await?;
    let response = require_success(response).await?;

    let item: UserContentItem = response
        .json()
        .await
        .map_err(|e| LauncherError::LauncherServer(format!("{parse_context}: {e:#}")))?;
    Ok(item)
}

#[derive(Clone, Copy)]
struct UploadKind {
    file_name: &'static str,
    mime: &'static str,
    send_context: &'static str,
    parse_context: &'static str,
    done_log: &'static str,
}

const SKIN_UPLOAD: UploadKind = UploadKind {
    file_name: "skin.png",
    mime: "image/png",
    send_context: "Не удалось загрузить скин",
    parse_context: "Не удалось распарсить ответ загрузки скина",
    done_log: "Скин загружен",
};

const MODEL_UPLOAD: UploadKind = UploadKind {
    file_name: "model.txt",
    mime: "text/plain",
    send_context: "Не удалось загрузить модель",
    parse_context: "Не удалось распарсить ответ загрузки модели",
    done_log: "Модель загружена",
};

async fn upload_content(
    state: &Mutex<GlobalState>,
    url_path: &str,
    file_data: Vec<u8>,
    kind: UploadKind,
) -> Result<UserContentItem> {
    with_launcher_session(state, || {
        let file_data = file_data.clone();
        async {
            let (token, server_url) = crate::launcher_server::api_context(state).await?;
            let url = format!("{server_url}{url_path}");
            let item = upload_multipart(
                &url,
                &token,
                file_data,
                kind.file_name,
                kind.mime,
                kind.send_context,
                kind.parse_context,
            )
            .await?;
            log_info!("{}: {:?}", kind.done_log, item.url);
            Ok(item)
        }
    })
    .await
}

async fn send_ok(
    state: &Mutex<GlobalState>,
    build: impl Fn(&Client, &str, &str) -> reqwest::RequestBuilder,
    context: &'static str,
) -> Result<()> {
    with_launcher_session(state, || async {
        let (token, server_url) = crate::launcher_server::api_context(state).await?;
        let request = build(crate::utils::http::http_client(), &server_url, &token);
        let response = send_launcher_server_labeled(request, || context.to_string()).await?;
        require_success(response).await?;
        Ok(())
    })
    .await
}

pub async fn upload_skin(
    state: &Mutex<GlobalState>,
    file_data: Vec<u8>,
    model: Option<&str>,
) -> Result<UserContentItem> {
    let mut url_path = "/v1/common/content/skins".to_string();
    if let Some(model) = model {
        url_path.push_str("?model=");
        url_path.push_str(model);
    }
    upload_content(state, &url_path, file_data, SKIN_UPLOAD).await
}

fn ensure_safe_uuid(uuid: &str) -> Result<()> {
    ensure_safe_relative_path(uuid, "uuid профиля")?;
    if uuid.is_empty()
        || !uuid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(LauncherError::InvalidInput(format!(
            "Некорректное значение uuid профиля: {uuid}"
        ))
        .into());
    }
    Ok(())
}

async fn list_content(
    state: &Mutex<GlobalState>,
    resource: &str,
    uuid: String,
) -> Result<Vec<UserContentItem>> {
    ensure_safe_uuid(&uuid)?;
    let (token, server_url) = crate::launcher_server::api_context(state).await?;
    let url = format!("{server_url}/v1/common/content/{resource}/{uuid}");
    api_get_json(&url, &token).await
}

async fn delete_content(
    state: &Mutex<GlobalState>,
    resource: &str,
    id: i64,
    done_log: &str,
) -> Result<()> {
    let path = format!("/v1/common/content/{resource}/{id}");
    send_ok(
        state,
        |client, server_url, token| {
            with_launcher_id(
                client
                    .delete(format!("{server_url}{path}"))
                    .bearer_auth(token),
            )
        },
        "Не удалось подключиться к серверу",
    )
    .await?;
    log_info!("{done_log}: id={id}");
    Ok(())
}

pub async fn list_skins(state: &Mutex<GlobalState>, uuid: String) -> Result<Vec<UserContentItem>> {
    with_launcher_session(state, || list_content(state, "skins", uuid.clone())).await
}

pub async fn delete_skin(state: &Mutex<GlobalState>, id: i64) -> Result<()> {
    delete_content(state, "skins", id, "Скин удалён").await
}

pub async fn set_active_skin(state: &Mutex<GlobalState>, id: i64) -> Result<()> {
    send_ok(
        state,
        |client, server_url, token| {
            with_launcher_id(
                client
                    .patch(format!("{server_url}/v1/common/content/skins/active"))
                    .bearer_auth(token)
                    .json(&serde_json::json!({ "id": id })),
            )
        },
        "Не удалось подключиться к серверу",
    )
    .await?;
    log_info!("Активный скин изменён: id={}", id);
    Ok(())
}

pub async fn upload_model(
    state: &Mutex<GlobalState>,
    file_content: String,
) -> Result<UserContentItem> {
    upload_content(
        state,
        "/v1/common/content/models",
        file_content.into_bytes(),
        MODEL_UPLOAD,
    )
    .await
}

pub async fn list_models(state: &Mutex<GlobalState>, uuid: String) -> Result<Vec<UserContentItem>> {
    with_launcher_session(state, || list_content(state, "models", uuid.clone())).await
}

pub async fn delete_model(state: &Mutex<GlobalState>, id: i64) -> Result<()> {
    delete_content(state, "models", id, "Модель удалена").await
}

#[cfg(test)]
mod tests;
