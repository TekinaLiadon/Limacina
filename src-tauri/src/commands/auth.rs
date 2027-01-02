use anyhow::{bail, Context, Result};
use tauri::State;
use tokio::sync::Mutex;

use crate::auth::{self, storage, AuthData};
use crate::commands::auth_offline;
use crate::commands::launcher_config::update_launcher_config;
use crate::log_err;
use crate::log_info;
use crate::state::config::load_config_or_default;
use crate::state::dto::{GlobalState, ProjectConfig, SessionTokens};
use crate::utils::errors::LauncherError;
use crate::utils::tauri_err::CommandResult;

pub(crate) async fn store_session(
    state: &Mutex<GlobalState>,
    data: &AuthData,
    fallback_username: &str,
    project_name: &str,
) -> (String, String) {
    let uuid = data.uuid();
    let username = data.username(fallback_username);

    let mut state = state.lock().await;
    state.session = Some(SessionTokens {
        access_token: data.tokens.access_token.clone(),
        uuid: uuid.clone(),
        username: username.clone(),
        project_name: project_name.to_string(),
    });

    (uuid, username)
}

pub(crate) async fn remember_login(
    state: &Mutex<GlobalState>,
    project_name: &str,
    username: &str,
    remember: bool,
) -> Result<()> {
    update_launcher_config(state, |config| {
        if remember {
            config.add_login(project_name, username);
        } else {
            config.remove_login(project_name, username);
        }
    })
    .await?;
    Ok(())
}

pub(crate) async fn persist_session_credentials(
    project_name: &str,
    username: &str,
    data: &AuthData,
) -> Result<()> {
    storage::save_credential(
        project_name,
        username,
        "refresh_token",
        &data.tokens.refresh_token,
    )
    .await?;
    Ok(())
}

fn transient_refresh_failure(e: anyhow::Error, log_text: &str) -> Result<AuthData> {
    log_err!("{log_text}");
    LauncherError::classify(Err::<AuthData, _>(e), LauncherError::AuthServer)
        .context("Не удалось обновить сессию. Проверьте подключение к серверу и повторите попытку")
}

static SESSION_RESTORE_LOCK: Mutex<()> = Mutex::const_new(());

pub(crate) async fn restore_and_persist_session(
    project_name: &str,
    username: &str,
    password: Option<&str>,
) -> Result<AuthData> {
    let _guard = SESSION_RESTORE_LOCK.lock().await;
    let data = restore_session(project_name, username, password).await?;
    persist_session_credentials(project_name, username, &data).await?;
    Ok(data)
}

async fn project_server_url(project_name: &str, offline_reason: &str) -> Result<String> {
    let project = load_config_or_default(project_name).await?;
    auth_offline::reject_offline_project(&project, offline_reason)?;
    project
        .resolved_server_url()
        .ok_or(LauncherError::ServerUrlMissing.into())
}

const LEGACY_CREDENTIAL_KINDS: &[&str] = &["password", "uuid"];

pub(crate) async fn wipe_project_credentials(
    project_name: &str,
    usernames: &[String],
) -> Result<()> {
    let mut failures: Vec<String> = Vec::new();
    for username in usernames {
        for kind in ["refresh_token"]
            .into_iter()
            .chain(LEGACY_CREDENTIAL_KINDS.iter().copied())
        {
            if let Err(e) = storage::delete_credential(project_name, username, kind).await {
                failures.push(format!("{username}/{kind}: {e}"));
            }
        }
    }
    if failures.is_empty() {
        return Ok(());
    }
    bail!(
        "Не удалось удалить сохранённые учётные данные: {}",
        failures.join("; ")
    );
}

fn validate_username(username: &str) -> Result<()> {
    if username.trim().is_empty() {
        bail!(LauncherError::UsernameEmpty);
    }
    Ok(())
}

fn validate_password(password: &str) -> Result<()> {
    if password.len() < 6 {
        bail!(LauncherError::PasswordTooShort);
    }
    Ok(())
}

async fn auth_target<'a>(
    project_name: &str,
    username: &'a str,
) -> Result<(&'a str, ProjectConfig)> {
    let username = username.trim();
    validate_username(username)?;
    let project = load_config_or_default(project_name).await?;
    Ok((username, project))
}

pub(crate) async fn restore_session(
    project_name: &str,
    username: &str,
    password: Option<&str>,
) -> Result<AuthData> {
    let server_url = project_server_url(project_name, "серверная авторизация недоступна").await?;

    let stored_token = storage::find_credential(project_name, username, "refresh_token").await;
    let (refresh_token, read_error) = match stored_token {
        Ok(token) => (token, None),
        Err(e) => {
            log_err!("restore_session: не удалось прочитать сохранённый refresh-токен ({e:#})");
            (None, Some(e))
        }
    };

    if let Some(refresh_token) = refresh_token {
        match auth::refresh(&server_url, &refresh_token).await {
            Ok(data) => return Ok(data),
            Err(e) if LauncherError::is_unauthorized(&e) => {
                log_err!(
                    "restore_session: сервер отклонил refresh-токен ({}), сверяем хранилище",
                    e
                );
                if let Some(data) =
                    refresh_after_rejection(project_name, username, &server_url, &refresh_token)
                        .await?
                {
                    return Ok(data);
                }
            }
            Err(e) => {
                let log_text = format!(
                    "restore_session: временный сбой refresh ({}), refresh-токен сохранён",
                    e
                );
                return transient_refresh_failure(e, &log_text);
            }
        }
    }

    let stored_password = password.map(|password| password.to_string());
    match stored_password {
        Some(password) => auth::login(&server_url, username, &password).await,
        None => {
            if let Some(e) = read_error {
                return LauncherError::classify::<AuthData>(
                    Err(e),
                    LauncherError::CredentialsStorage,
                )
                .context("Не удалось прочитать сохранённые учётные данные. Повторите попытку");
            }
            bail!(LauncherError::NoSavedCredentials(username.to_string()))
        }
    }
}

async fn refresh_after_rejection(
    project_name: &str,
    username: &str,
    server_url: &str,
    rejected_token: &str,
) -> Result<Option<AuthData>> {
    let current = storage::find_credential(project_name, username, "refresh_token").await;
    match current {
        Ok(Some(current)) if current != rejected_token => {
            log_err!(
                "restore_session: refresh-токен уже сменён параллельным вызовом, повторяем с новым"
            );
            match auth::refresh(server_url, &current).await {
                Ok(data) => Ok(Some(data)),
                Err(e) if LauncherError::is_unauthorized(&e) => {
                    log_err!(
                        "restore_session: сервер отклонил и обновлённый токен ({}), удаляем",
                        e
                    );
                    let _ =
                        storage::delete_credential(project_name, username, "refresh_token").await;
                    Ok(None)
                }
                Err(e) => {
                    let log_text = format!(
                        "restore_session: временный сбой повторного refresh ({}), токен сохранён",
                        e
                    );
                    transient_refresh_failure(e, &log_text).map(Some)
                }
            }
        }
        Ok(Some(_)) => {
            let _ = storage::delete_credential(project_name, username, "refresh_token").await;
            Ok(None)
        }
        Ok(None) => Ok(None),
        Err(e) => {
            log_err!(
                "restore_session: не удалось перечитать refresh-токен ({e:#}), запись не тронута"
            );
            Ok(None)
        }
    }
}

#[tauri::command]
pub async fn auth_register(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
    username: String,
    password: String,
) -> CommandResult<()> {
    register_account(state.inner(), &project_name, &username, &password).await?;
    Ok(())
}

async fn register_account(
    state: &Mutex<GlobalState>,
    project_name: &str,
    username: &str,
    password: &str,
) -> Result<()> {
    let username = username.trim();
    let server_url = project_server_url(project_name, "регистрация недоступна").await?;
    validate_username(username)?;
    validate_password(password)?;

    let data = auth::register(&server_url, username, password).await?;

    persist_session_credentials(project_name, username, &data).await?;
    remember_login(state, project_name, username, true).await?;
    store_session(state, &data, username, project_name).await;

    Ok(())
}

#[tauri::command]
pub async fn auth_login(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
    username: String,
    password: String,
    remember_me: bool,
) -> CommandResult<()> {
    login_account(
        state.inner(),
        &project_name,
        &username,
        &password,
        remember_me,
    )
    .await?;
    Ok(())
}

async fn login_account(
    state: &Mutex<GlobalState>,
    project_name: &str,
    username: &str,
    password: &str,
    remember_me: bool,
) -> Result<()> {
    let (username, project) = auth_target(project_name, username).await?;

    if !project.online {
        return auth_offline::login(state, project_name, username, remember_me).await;
    }

    validate_password(password)?;

    let data = login_online_session(project_name, username, password, remember_me).await?;

    remember_login(state, project_name, username, remember_me).await?;
    store_session(state, &data, username, project_name).await;

    Ok(())
}

async fn login_online_session(
    project_name: &str,
    username: &str,
    password: &str,
    remember_me: bool,
) -> Result<AuthData> {
    let _guard = SESSION_RESTORE_LOCK.lock().await;
    let data = restore_session(project_name, username, Some(password)).await?;
    if remember_me {
        persist_session_credentials(project_name, username, &data).await?;
    } else {
        wipe_project_credentials(project_name, &[username.to_string()]).await?;
    }
    Ok(data)
}

#[tauri::command]
pub async fn auth_refresh(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
    username: String,
) -> CommandResult<()> {
    auth_refresh_flow(state.inner(), &project_name, &username).await?;
    Ok(())
}

async fn auth_refresh_flow(
    state: &Mutex<GlobalState>,
    project_name: &str,
    username: &str,
) -> Result<()> {
    let (username, project) = auth_target(project_name, username).await?;

    if !project.online {
        return auth_offline::refresh(state, project_name, username).await;
    }

    let auth_data = restore_and_persist_session(project_name, username, None).await?;
    store_session(state, &auth_data, username, project_name).await;

    Ok(())
}

#[tauri::command]
pub async fn auth_logins(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
) -> CommandResult<Vec<String>> {
    let state = state.lock().await;
    let logins = state
        .launcher_config
        .as_ref()
        .map(|lc| lc.get_logins(&project_name))
        .unwrap_or_default();
    Ok(logins)
}

async fn change_password_flow(
    state: &Mutex<GlobalState>,
    project_name: &str,
    old_password: &str,
    new_password: &str,
) -> Result<()> {
    validate_password(new_password)?;
    if old_password == new_password {
        bail!(LauncherError::PasswordUnchanged);
    }

    let (username, access_token) = {
        let state = state.lock().await;
        let session = state.session()?;
        auth_offline::reject_offline_session(session, "смена пароля недоступна")?;
        if project_name != state.project_config.project_name {
            bail!(LauncherError::ProjectNotSelected);
        }
        let session = state.session_for_project(project_name)?;
        (session.username.clone(), session.access_token.clone())
    };

    let data = change_password_session(
        project_name,
        &username,
        &access_token,
        old_password,
        new_password,
    )
    .await?;

    store_session(state, &data, &username, project_name).await;

    log_info!("Пароль изменён: {}", username);

    Ok(())
}

async fn change_password_session(
    project_name: &str,
    username: &str,
    access_token: &str,
    old_password: &str,
    new_password: &str,
) -> Result<AuthData> {
    let server_url = project_server_url(project_name, "смена пароля недоступна").await?;

    let _guard = SESSION_RESTORE_LOCK.lock().await;
    let data = auth::change_password(&server_url, access_token, old_password, new_password)
        .await
        .context("Не удалось сменить пароль")?;

    let remembered = storage::find_credential(project_name, username, "refresh_token").await;
    match remembered {
        Ok(Some(_)) => {
            storage::save_credential(
                project_name,
                username,
                "refresh_token",
                &data.tokens.refresh_token,
            )
            .await?;
        }
        Ok(None) => {
            log_info!(
                "Смена пароля: аккаунт \"{username}\" не запомнен, refresh-токен не сохраняется"
            );
        }
        Err(e) => {
            log_err!(
                "Смена пароля: не удалось прочитать сохранённый токен \"{username}\" ({e:#}), refresh-токен не сохраняется"
            );
        }
    }

    Ok(data)
}

#[tauri::command]
pub async fn change_password(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
    old_password: String,
    new_password: String,
) -> CommandResult<()> {
    change_password_flow(state.inner(), &project_name, &old_password, &new_password).await?;
    Ok(())
}

#[tauri::command]
pub async fn delete_account(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
    username: String,
) -> CommandResult<()> {
    delete_account_flow(state.inner(), &project_name, &username).await?;
    Ok(())
}

async fn delete_account_flow(
    state: &Mutex<GlobalState>,
    project_name: &str,
    username: &str,
) -> Result<()> {
    let _guard = SESSION_RESTORE_LOCK.lock().await;

    match storage::find_credential(project_name, username, "refresh_token").await {
        Ok(Some(refresh_token)) => {
            if !refresh_token.is_empty() {
                if let Ok(server_url) =
                    project_server_url(project_name, "удаление аккаунта недоступно").await
                {
                    if let Err(e) = auth::invalidate(&server_url, &refresh_token).await {
                        log_err!("Не удалось отозвать токен на сервере: {}", e);
                    }
                }
            }
        }
        Ok(None) => {}
        Err(e) => {
            log_err!(
                "Удаление аккаунта: не удалось прочитать сохранённый токен \"{username}\" ({e:#}), отзыв на сервере пропущен"
            );
        }
    }

    wipe_project_credentials(project_name, &[username.to_string()]).await?;

    {
        let mut guard = state.lock().await;
        if guard.session.as_ref().is_some_and(|session| {
            session.project_name == project_name && session.username == username
        }) {
            guard.session = None;
        }
    }

    remember_login(state, project_name, username, false).await
}

#[cfg(test)]
mod tests;
