use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::de::DeserializeOwned;
use tokio::time::sleep;

use super::structs::{ModrinthProject, ModrinthVersion, SearchResponse};
use crate::log_err;
use crate::utils::errors::LauncherError;
use crate::utils::http::{
    http_client, read_json_capped, require_success, retry_after_seconds, MAX_JSON_BODY_BYTES,
};
use crate::utils::semaphore::{is_retryable_failure, retry_delay, MAX_RETRIES};

const API_BASE_PROD: &str = "https://api.modrinth.com/v2";

static API_BASE_OVERRIDE: OnceLock<std::sync::RwLock<Option<String>>> = OnceLock::new();

pub(crate) fn api_base() -> String {
    API_BASE_OVERRIDE
        .get_or_init(|| std::sync::RwLock::new(None))
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| API_BASE_PROD.to_string())
}

#[cfg(test)]
pub(crate) fn override_api_base_for_tests(base: String) {
    *API_BASE_OVERRIDE
        .get_or_init(|| std::sync::RwLock::new(None))
        .write()
        .unwrap_or_else(|e| e.into_inner()) = Some(base);
}

#[cfg(test)]
pub(crate) fn clear_response_cache_for_tests() {
    if let Some(mut guard) = response_cache_guard() {
        guard.clear();
    }
}

fn json_param(values: &[String]) -> String {
    serde_json::to_string(values).unwrap_or_else(|_| "[]".to_string())
}

const CACHE_TTL: Duration = Duration::from_secs(300);
const CACHE_MAX_ENTRIES: usize = 256;
const CACHE_MAX_TOTAL_BYTES: usize = 4 * 1024 * 1024;

type ResponseCache = HashMap<String, (std::time::Instant, serde_json::Value, usize)>;

fn response_cache() -> &'static std::sync::Mutex<ResponseCache> {
    static CACHE: OnceLock<std::sync::Mutex<ResponseCache>> = OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn response_cache_guard() -> Option<std::sync::MutexGuard<'static, ResponseCache>> {
    match response_cache().lock() {
        Ok(guard) => Some(guard),
        Err(e) => {
            log_err!(
                "[modrinth] Не удалось получить доступ к кэшу ответов: {}",
                e
            );
            None
        }
    }
}

fn json_size(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::Null => 4,
        serde_json::Value::Bool(_) => 4,
        serde_json::Value::Number(n) => n.to_string().len(),
        serde_json::Value::String(s) => s.len() + 2,
        serde_json::Value::Array(items) => {
            2 + items.len() + items.iter().map(json_size).sum::<usize>()
        }
        serde_json::Value::Object(map) => {
            2 + map
                .iter()
                .map(|(key, value)| key.len() + 4 + json_size(value))
                .sum::<usize>()
        }
    }
}

fn cache_insert(cache_key: String, value: serde_json::Value) {
    let Some(mut guard) = response_cache_guard() else {
        return;
    };
    let size = json_size(&value);
    if size > CACHE_MAX_TOTAL_BYTES {
        return;
    }
    guard.retain(|_, (stored_at, _, _)| stored_at.elapsed() < CACHE_TTL);
    let mut total_bytes: usize = guard.values().map(|(_, _, s)| *s).sum();
    while guard.len() >= CACHE_MAX_ENTRIES || total_bytes + size > CACHE_MAX_TOTAL_BYTES {
        let Some(oldest) = guard
            .iter()
            .min_by_key(|(_, (stored_at, _, _))| *stored_at)
            .map(|(key, _)| key.clone())
        else {
            break;
        };
        if let Some((_, _, removed_size)) = guard.remove(&oldest) {
            total_bytes = total_bytes.saturating_sub(removed_size);
        }
    }
    guard.insert(cache_key, (std::time::Instant::now(), value, size));
}

async fn get_json<T: DeserializeOwned>(path: &str, query: &[(&str, String)]) -> Result<T> {
    let url = format!("{}{}", api_base(), path);
    let cache_key = build_cache_key(path, query);

    if let Some(guard) = response_cache_guard() {
        if let Some((stored_at, value, _)) = guard.get(&cache_key).cloned() {
            if stored_at.elapsed() < CACHE_TTL {
                return serde_json::from_value(value).map_err(|e| {
                    LauncherError::Modrinth(format!(
                        "Не удалось разобрать кэшированный ответ от {url}: {e}"
                    ))
                    .into()
                });
            }
        }
    }

    let client = http_client();
    let value: serde_json::Value = metadata_request_json(
        client.get(&url).query(query),
        &format!("Не удалось отправить запрос на {url}"),
        &format!("Не удалось прочитать ответ от {url}"),
    )
    .await?;

    let parsed = serde_json::from_value::<T>(value.clone()).map_err(|e| {
        LauncherError::Modrinth(format!("Не удалось разобрать ответ от {url}: {e}"))
    })?;
    cache_insert(cache_key, value);
    Ok(parsed)
}

fn build_cache_key(path: &str, query: &[(&str, String)]) -> String {
    let query_json = serde_json::to_string(query).unwrap_or_default();
    format!("GET {}{} {}", api_base(), path, query_json)
}

pub async fn search(
    query: &str,
    facets: &[Vec<String>],
    index: &str,
    offset: u32,
    limit: u32,
) -> Result<SearchResponse> {
    let facets_json = serde_json::to_string(facets)
        .map_err(|e| LauncherError::Modrinth(format!("Не удалось сериализовать фильтры: {e:#}")))?;
    get_json(
        "/search",
        &[
            ("query", query.to_string()),
            ("facets", facets_json),
            ("index", index.to_string()),
            ("offset", offset.to_string()),
            ("limit", limit.to_string()),
        ],
    )
    .await
}

pub async fn get_project(id_or_slug: &str) -> Result<ModrinthProject> {
    get_json(&format!("/project/{}", id_or_slug), &[]).await
}

pub async fn get_projects(ids: &[String]) -> Result<Vec<ModrinthProject>> {
    let mut sorted = ids.to_vec();
    sorted.sort();
    get_json("/projects", &[("ids", json_param(&sorted))]).await
}

fn loaders_game_versions_query(
    loaders: &[String],
    game_versions: &[String],
) -> Vec<(&'static str, String)> {
    let mut query: Vec<(&'static str, String)> = Vec::new();
    if !loaders.is_empty() {
        query.push(("loaders", json_param(loaders)));
    }
    if !game_versions.is_empty() {
        query.push(("game_versions", json_param(game_versions)));
    }
    query
}

pub async fn get_project_versions(
    id_or_slug: &str,
    loaders: &[String],
    game_versions: &[String],
) -> Result<Vec<ModrinthVersion>> {
    let query = loaders_game_versions_query(loaders, game_versions);
    get_json(&format!("/project/{}/version", id_or_slug), &query).await
}

pub async fn get_version(version_id: &str) -> Result<ModrinthVersion> {
    get_json(&format!("/version/{}", version_id), &[]).await
}

pub async fn get_versions(version_ids: &[String]) -> Result<Vec<ModrinthVersion>> {
    get_json("/versions", &[("ids", json_param(version_ids))]).await
}

const RETRY_AFTER_MAX_SECS: u64 = 30;

fn retry_after_header(response: &reqwest::Response) -> Option<Duration> {
    if response.status() != reqwest::StatusCode::TOO_MANY_REQUESTS {
        return None;
    }
    let seconds = retry_after_seconds(response.headers())?;
    Some(Duration::from_secs(seconds.min(RETRY_AFTER_MAX_SECS)))
}

async fn send_json_attempt<T: DeserializeOwned>(
    request: reqwest::RequestBuilder,
    connect_context: &str,
    parse_context: &str,
) -> (Result<T>, Option<Duration>) {
    let response = match request.send().await {
        Ok(response) => response,
        Err(e) => {
            return (
                Err(anyhow::Error::from(e).context(connect_context.to_string())),
                None,
            );
        }
    };
    let retry_after = retry_after_header(&response);
    let response = match require_success(response).await {
        Ok(response) => response,
        Err(error) => return (Err(error), retry_after),
    };
    let response_url = response.url().to_string();
    let parsed =
        match read_json_capped::<T>(response, &response_url, MAX_JSON_BODY_BYTES, parse_context)
            .await
        {
            Ok(parsed) => parsed,
            Err(e) => return (Err(e), retry_after),
        };
    (Ok(parsed), retry_after)
}

async fn metadata_request_json<T: DeserializeOwned>(
    request: reqwest::RequestBuilder,
    connect_context: &str,
    parse_context: &str,
) -> Result<T> {
    let mut attempt: usize = 1;
    loop {
        let attempt_request = request.try_clone().ok_or_else(|| {
            anyhow!("Не удалось подготовить повтор запроса Modrinth: {connect_context}")
        })?;
        let (result, retry_after) =
            send_json_attempt::<T>(attempt_request, connect_context, parse_context).await;
        match result {
            Ok(value) => return Ok(value),
            Err(error) => {
                if attempt >= MAX_RETRIES || !is_retryable_failure(&error) {
                    return Err(error);
                }
                let delay = retry_after.unwrap_or_else(|| retry_delay(attempt, connect_context));
                log_err!(
                    "[modrinth] Запрос не удался (попытка {attempt}/{MAX_RETRIES}), повтор через {} мс: {connect_context}: {error:#}",
                    delay.as_millis()
                );
                sleep(delay).await;
                attempt += 1;
            }
        }
    }
}

async fn post_version_files(
    path: &str,
    hashes: &[String],
    loaders: &[String],
    game_versions: &[String],
) -> Result<HashMap<String, ModrinthVersion>> {
    #[derive(serde::Serialize)]
    struct HashesQuery<'a> {
        hashes: &'a [String],
        algorithm: &'a str,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        loaders: Vec<String>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        game_versions: Vec<String>,
        version_types: Vec<String>,
    }

    let body = HashesQuery {
        hashes,
        algorithm: "sha1",
        loaders: loaders.to_vec(),
        game_versions: game_versions.to_vec(),
        version_types: vec!["release".to_string()],
    };
    let url = format!("{}{}", api_base(), path);
    let client = http_client();
    metadata_request_json(
        client.post(&url).json(&body),
        &format!("Не удалось отправить запрос на {url}"),
        &format!("Не удалось прочитать ответ от {url}"),
    )
    .await
}

pub async fn get_versions_from_hashes(
    hashes: &[String],
    loaders: &[String],
    game_versions: &[String],
) -> Result<HashMap<String, ModrinthVersion>> {
    post_version_files("/version_files", hashes, loaders, game_versions).await
}

pub async fn get_version_updates_from_hashes(
    hashes: &[String],
    loaders: &[String],
    game_versions: &[String],
) -> Result<HashMap<String, ModrinthVersion>> {
    post_version_files("/version_files/update", hashes, loaders, game_versions).await
}

#[cfg(test)]
mod tests;
