use crate::log_err;
use crate::utils::env_info::default_server_url;
use crate::utils::errors::{LauncherError, INTERNAL_ERROR_CODE};
use crate::utils::truncate_chars;
use std::sync::{Mutex, OnceLock};

const SERVER_URL_PLACEHOLDER: &str = "<адрес сервера>";

const COMMAND_MESSAGE_LIMIT: usize = 400;

static KNOWN_SERVER_URLS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn known_server_urls() -> &'static Mutex<Vec<String>> {
    KNOWN_SERVER_URLS.get_or_init(|| Mutex::new(Vec::new()))
}

pub(crate) fn remember_server_url(url: &str) {
    let base = url.trim().trim_end_matches('/');
    if base.is_empty() {
        return;
    }
    let mut urls = known_server_urls()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if !urls.iter().any(|known| known == base) {
        urls.push(base.to_string());
    }
}

fn bounded_message(message: &str) -> String {
    truncate_chars(message, COMMAND_MESSAGE_LIMIT)
}

fn redact_server_url(message: String, server_url: Option<&str>) -> String {
    let Some(base) = server_url.map(|url| url.trim().trim_end_matches('/')) else {
        return message;
    };
    if base.is_empty() {
        return message;
    }
    let mut redacted = message.replace(base, SERVER_URL_PLACEHOLDER);
    if let Some(host) = base
        .strip_prefix("http://")
        .and_then(|h| h.strip_suffix(":80"))
    {
        redacted = redacted.replace(&format!("http://{host}"), SERVER_URL_PLACEHOLDER);
    }
    if let Some(host) = base
        .strip_prefix("https://")
        .and_then(|h| h.strip_suffix(":443"))
    {
        redacted = redacted.replace(&format!("https://{host}"), SERVER_URL_PLACEHOLDER);
    }
    redacted
}

pub(crate) fn redact_known_server_urls(message: String) -> String {
    let mut redacted = redact_server_url(message, default_server_url().as_deref());
    let known = known_server_urls()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for url in known.iter() {
        redacted = redact_server_url(redacted, Some(url));
    }
    redacted
}

#[derive(Debug, serde::Serialize)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    fn typed(error: &LauncherError) -> Self {
        Self {
            code: error.code().to_string(),
            message: bounded_message(&redact_known_server_urls(error.to_string())),
        }
    }

    fn internal(message: String) -> Self {
        Self {
            code: INTERNAL_ERROR_CODE.to_string(),
            message: bounded_message(&redact_known_server_urls(message)),
        }
    }
}

impl From<anyhow::Error> for CommandError {
    fn from(error: anyhow::Error) -> Self {
        log_err!("{}", bounded_message(&format!("{:#}", error)));
        match LauncherError::in_chain(&error) {
            Some(typed) => Self::typed(typed),
            None => Self::internal(format!("{:#}", error)),
        }
    }
}

impl From<LauncherError> for CommandError {
    fn from(error: LauncherError) -> Self {
        Self::typed(&error)
    }
}

pub type CommandResult<T> = Result<T, CommandError>;

#[cfg(test)]
mod tests;
