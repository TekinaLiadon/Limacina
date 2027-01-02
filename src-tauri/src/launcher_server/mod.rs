pub mod downloader;
pub mod user_content;

use anyhow::{bail, Context, Result};
use std::future::Future;
use tokio::sync::Mutex;

use crate::log_err;
use crate::log_info;
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::utils::errors::LauncherError;
use crate::utils::http::{http_client, read_error_body_text, with_launcher_id};

pub(crate) async fn fetch_project_config(base_url: &str) -> Result<ProjectConfig> {
    let response = LauncherError::classify(
        crate::utils::http::send_launcher_server(with_launcher_id(
            http_client().get(format!("{base_url}/v1/launcher/config")),
        ))
        .await
        .with_context(|| format!("Не удалось подключиться к {}", base_url)),
        LauncherError::LauncherServer,
    )?;

    if !response.status().is_success() {
        let status = response.status();
        let body = read_error_body_text(response, base_url).await;
        log_err!("Сервер вернул {} при запросе конфига: {}", status, body);
        bail!(LauncherError::LauncherServer(format!(
            "Сервер {} вернул {} при запросе конфига проекта",
            base_url, status
        )));
    }

    let config: ProjectConfig = LauncherError::classify(
        response
            .json()
            .await
            .context("Не удалось распарсить конфиг с сервера"),
        LauncherError::LauncherServer,
    )?;

    if config.project_name.trim().is_empty() {
        bail!(LauncherError::LauncherServer(
            "Сервер не вернул название проекта".to_string()
        ));
    }

    Ok(config)
}

pub(crate) async fn api_context(state: &Mutex<GlobalState>) -> Result<(String, String)> {
    let guard = state.lock().await;
    let token = guard.session()?.access_token.clone();
    let server_url = guard
        .project_config
        .resolved_server_url()
        .ok_or(LauncherError::ServerUrlMissing)?;
    Ok((token, server_url))
}

fn is_unauthorized_error(error: &anyhow::Error) -> bool {
    LauncherError::is_unauthorized(error)
}

async fn session_identity(state: &Mutex<GlobalState>) -> Result<(String, String)> {
    let guard = state.lock().await;
    let session = guard.session()?;
    Ok((session.project_name.clone(), session.username.clone()))
}

pub(crate) async fn with_session_retry<T, Fut>(
    state: &Mutex<GlobalState>,
    request: impl Fn() -> Fut,
) -> Result<T>
where
    Fut: Future<Output = Result<T>>,
{
    match request().await {
        Ok(value) => Ok(value),
        Err(error) if LauncherError::is_unauthorized(&error) => {
            let (project_name, username) = session_identity(state).await?;
            log_info!(
                "Сервер вернул 401: восстанавливаем сессию \"{username}\" и повторяем запрос"
            );
            let data =
                crate::commands::auth::restore_and_persist_session(&project_name, &username, None)
                    .await?;
            {
                let mut guard = state.lock().await;
                if let Some(session) = guard.session.as_mut() {
                    session.access_token = data.tokens.access_token.clone();
                }
            }
            request().await
        }
        Err(error) => Err(error),
    }
}

pub(crate) async fn with_launcher_session<T, F, Fut>(
    state: &Mutex<GlobalState>,
    request: F,
) -> Result<T>
where
    F: Fn() -> Fut,
    Fut: Future<Output = Result<T>>,
{
    LauncherError::classify(
        with_session_retry(state, request).await,
        LauncherError::LauncherServer,
    )
}

#[cfg(test)]
mod tests;
