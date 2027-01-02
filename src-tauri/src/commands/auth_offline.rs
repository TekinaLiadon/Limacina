use anyhow::{bail, Result};
use tokio::sync::Mutex;

use crate::auth;
use crate::commands::auth::{remember_login, store_session};
use crate::state::dto::{GlobalState, ProjectConfig, SessionTokens};
use crate::utils::errors::LauncherError;

pub(crate) async fn login(
    state: &Mutex<GlobalState>,
    project_name: &str,
    username: &str,
    remember_me: bool,
) -> Result<()> {
    if username.is_empty() {
        bail!(LauncherError::UsernameEmpty);
    }
    let data = auth::offline(username);
    store_session(state, &data, username, project_name).await;
    remember_login(state, project_name, username, remember_me).await
}

pub(crate) async fn refresh(
    state: &Mutex<GlobalState>,
    project_name: &str,
    username: &str,
) -> Result<()> {
    let data = auth::offline(username);
    store_session(state, &data, username, project_name).await;
    Ok(())
}

pub(crate) fn reject_offline_session(session: &SessionTokens, reason: &str) -> Result<()> {
    if session.access_token == auth::OFFLINE_ACCESS_TOKEN {
        bail!(LauncherError::OfflineProfile(reason.to_string()));
    }
    Ok(())
}

pub(crate) fn reject_offline_project(project: &ProjectConfig, reason: &str) -> Result<()> {
    if !project.online {
        bail!(LauncherError::OfflineProfile(reason.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
