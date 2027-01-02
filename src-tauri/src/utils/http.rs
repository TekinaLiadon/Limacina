use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::{Client, ClientBuilder, RequestBuilder, Response, StatusCode};

use crate::state::launch_state::cancellable;
use crate::utils::errors::LauncherError;
use crate::utils::install_id::{install_id, LAUNCHER_ID_HEADER};
use crate::utils::truncate_chars;

static HTTP_CLIENT: OnceLock<Client> = OnceLock::new();

pub const USER_AGENT: &str = concat!(
    "TekinaLiadon/Limacina/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/TekinaLiadon/Limacina)"
);

const READ_TIMEOUT: Duration = Duration::from_secs(30);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(30 * 60);
pub(crate) const MAX_JSON_BODY_BYTES: u64 = 16 * 1024 * 1024;

pub(crate) fn base_client_builder() -> ClientBuilder {
    Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(READ_TIMEOUT)
        .timeout(TOTAL_TIMEOUT)
        .user_agent(USER_AGENT)
}

pub fn http_client() -> &'static Client {
    HTTP_CLIENT.get_or_init(|| {
        base_client_builder()
            .build()
            .unwrap_or_else(|_| Client::new())
    })
}

pub(crate) fn with_launcher_id(request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    match install_id() {
        Some(id) => request.header(LAUNCHER_ID_HEADER, id),
        None => request,
    }
}

pub(crate) async fn send_launcher_server(
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response> {
    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }
    cancellable(crate::utils::launcher_rate_limit::acquire()).await?;
    let response = cancellable(request.send())
        .await?
        .context("Не удалось выполнить HTTP-запрос")?;
    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }
    crate::utils::launcher_rate_limit::register_server_throttle(
        response.status().as_u16(),
        response.headers(),
    );
    Ok(response)
}

async fn send_labeled(
    request: RequestBuilder,
    wrap: impl FnOnce(String) -> LauncherError,
    error_context: impl FnOnce() -> String,
) -> Result<Response> {
    send_launcher_server(request).await.map_err(|e| {
        if LauncherError::is_cancelled_error(&e) {
            return e;
        }
        wrap(format!("{}: {e:#}", error_context())).into()
    })
}

pub(crate) async fn send_launcher_server_labeled(
    request: RequestBuilder,
    error_context: impl FnOnce() -> String,
) -> Result<Response> {
    send_labeled(request, LauncherError::LauncherServer, error_context).await
}

const ERROR_BODY_LIMIT: usize = 256;
const ERROR_BODY_READ_LIMIT: u64 = 64 * 1024;

pub(crate) fn bounded_error_body(text: &str) -> String {
    truncate_chars(text.trim(), ERROR_BODY_LIMIT)
}

pub(crate) async fn read_body_capped(
    mut response: reqwest::Response,
    url: &str,
    max_bytes: u64,
) -> Result<Vec<u8>> {
    if let Some(length) = response.content_length() {
        if length > max_bytes {
            return Err(LauncherError::SizeLimit(format!(
                "{url}: размер тела ответа {length} байт, ожидалось не более {max_bytes}"
            ))
            .into());
        }
    }

    let mut body = Vec::new();
    loop {
        if crate::state::launch_state::is_launch_cancelled() {
            return Err(LauncherError::Cancelled.into());
        }
        let chunk = cancellable(response.chunk()).await?.map_err(|e| {
            LauncherError::Http(format!("Не удалось прочитать ответ от {url}: {e:#}"))
        })?;
        let Some(chunk) = chunk else { break };
        let total = body.len() as u64 + chunk.len() as u64;
        if total > max_bytes {
            return Err(LauncherError::SizeLimit(format!(
                "{url}: получено {total} байт, ожидалось не более {max_bytes}"
            ))
            .into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

pub(crate) async fn read_json_capped<T: DeserializeOwned>(
    response: reqwest::Response,
    url: &str,
    max_bytes: u64,
    parse_context: &str,
) -> Result<T> {
    let bytes = read_body_capped(response, url, max_bytes).await?;
    serde_json::from_slice(&bytes)
        .map_err(|e| LauncherError::Http(format!("{parse_context}: {e:#}")).into())
}

pub(crate) async fn read_error_body_text(response: reqwest::Response, url: &str) -> String {
    match read_body_capped(response, url, ERROR_BODY_READ_LIMIT).await {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) => format!("(тело ответа не прочитано: {e})"),
    }
}

pub(crate) fn retry_after_seconds(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
}

pub(crate) async fn require_success(response: reqwest::Response) -> Result<reqwest::Response> {
    if !response.status().is_success() {
        let status = response.status().as_u16();
        let text = read_error_body_text(response, "ответ сервера").await;
        let message = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(String::from))
            .map(|m| bounded_error_body(&m))
            .unwrap_or_else(|| bounded_error_body(&text));
        return Err(LauncherError::HttpStatus { status, message }.into());
    }
    Ok(response)
}

pub(crate) async fn fetch_hash_map(
    client: &Client,
    url: &str,
    max_bytes: u64,
    send_context: impl FnOnce() -> String,
    status_message: impl FnOnce(StatusCode, &str) -> String,
    parse_error: impl FnOnce(serde_json::Error) -> anyhow::Error,
) -> Result<(HashMap<String, String>, Option<u64>)> {
    let response = send_launcher_server_labeled(client.get(url), send_context).await?;
    if !response.status().is_success() {
        let status = response.status();
        let body = read_error_body_text(response, url).await;
        return Err(LauncherError::HttpStatus {
            status: status.as_u16(),
            message: status_message(status, &body),
        }
        .into());
    }
    let total = response
        .headers()
        .get("x-total-count")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let bytes = read_body_capped(response, url, max_bytes).await?;
    let list = serde_json::from_slice(&bytes).map_err(parse_error)?;
    Ok((list, total))
}

pub(crate) async fn request_json<T: DeserializeOwned>(
    request: reqwest::RequestBuilder,
    connect_context: &str,
    parse_context: &str,
) -> Result<T> {
    let response =
        send_labeled(request, LauncherError::Http, || connect_context.to_string()).await?;
    let response = require_success(response).await?;
    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }
    let parsed: T = cancellable(response.json())
        .await?
        .map_err(|e| LauncherError::Http(format!("{parse_context}: {e:#}")))?;
    Ok(parsed)
}

#[cfg(test)]
mod tests;
