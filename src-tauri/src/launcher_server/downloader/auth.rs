use crate::launcher_server::api_context;
use crate::log_info;
use crate::state::dto::GlobalState;
use crate::utils::errors::LauncherError;
use anyhow::Result;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use reqwest::Client;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex as StdMutex, OnceLock};
use tokio::sync::Mutex;

use super::files::SyncSource;

const MAX_AUTH_CLIENT_CACHE: usize = 16;

struct AuthClientCache {
    clients: HashMap<String, Client>,
    order: VecDeque<String>,
}

static AUTH_CLIENT_CACHE: OnceLock<StdMutex<AuthClientCache>> = OnceLock::new();

#[cfg(test)]
static AUTH_CLIENT_BUILD_COUNTS: OnceLock<StdMutex<HashMap<String, usize>>> = OnceLock::new();

#[cfg(test)]
static AUTH_CLIENT_TEST_LOCK: StdMutex<()> = StdMutex::new(());

#[cfg(test)]
pub(super) fn reset_auth_client_cache() {
    let cache = AUTH_CLIENT_CACHE.get_or_init(|| {
        StdMutex::new(AuthClientCache {
            clients: HashMap::new(),
            order: VecDeque::new(),
        })
    });
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    guard.clients.clear();
    guard.order.clear();
}

pub(crate) fn build_auth_client(token: &str) -> Result<Client> {
    let cache = AUTH_CLIENT_CACHE.get_or_init(|| {
        StdMutex::new(AuthClientCache {
            clients: HashMap::new(),
            order: VecDeque::new(),
        })
    });
    {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(client) = guard.clients.get(token) {
            return Ok(client.clone());
        }
    }
    let client = build_auth_client_uncached(token)?;
    #[cfg(test)]
    record_build_for_tests(token);
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if !guard.clients.contains_key(token) {
        while guard.order.len() >= MAX_AUTH_CLIENT_CACHE {
            if let Some(evicted) = guard.order.pop_front() {
                guard.clients.remove(&evicted);
            }
        }
        guard.order.push_back(token.to_string());
    }
    guard.clients.insert(token.to_string(), client.clone());
    Ok(client)
}

#[cfg(test)]
fn record_build_for_tests(token: &str) {
    let counts = AUTH_CLIENT_BUILD_COUNTS.get_or_init(|| StdMutex::new(HashMap::new()));
    let mut guard = counts.lock().unwrap_or_else(|e| e.into_inner());
    *guard.entry(token.to_string()).or_insert(0) += 1;
}

#[cfg(test)]
fn auth_client_builds(token: &str) -> usize {
    AUTH_CLIENT_BUILD_COUNTS
        .get_or_init(|| StdMutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(token)
        .copied()
        .unwrap_or(0)
}

fn build_auth_client_uncached(token: &str) -> Result<Client> {
    let mut headers = HeaderMap::new();
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {}", token)).map_err(|e| {
            LauncherError::AuthServer(format!("Некорректный токен авторизации: {e:#}"))
        })?,
    );
    if let Some(id) = crate::utils::install_id::install_id() {
        headers.insert(
            crate::utils::install_id::LAUNCHER_ID_HEADER,
            HeaderValue::from_str(id).map_err(|e| {
                LauncherError::AuthServer(format!("Некорректный ID установки: {e:#}"))
            })?,
        );
    }
    Ok(crate::utils::http::base_client_builder()
        .default_headers(headers)
        .build()
        .map_err(|e| LauncherError::AuthServer(format!("Не удалось создать HTTP клиент: {e:#}")))?)
}

pub(crate) struct ApiContext {
    pub client: Client,
    pub server_url: String,
}

pub(crate) async fn require_api_client(state: &Mutex<GlobalState>) -> Result<ApiContext> {
    let (token, server_url) = api_context(state).await?;
    Ok(ApiContext {
        client: super::build_auth_client(&token)?,
        server_url,
    })
}

pub(super) async fn online_api_context(
    project_name: &str,
    state: &Mutex<GlobalState>,
    source: &SyncSource,
) -> Result<Option<ApiContext>> {
    let online = state.lock().await.project_config.online;
    if !online {
        log_info!(
            "{} Одиночный профиль {}: {}",
            source.log_prefix,
            project_name,
            source.offline_note
        );
        return Ok(None);
    }

    Ok(Some(require_api_client(state).await?))
}

#[cfg(test)]
mod auth_client_cache_tests {
    use super::{
        auth_client_builds, build_auth_client, reset_auth_client_cache, AUTH_CLIENT_TEST_LOCK,
        MAX_AUTH_CLIENT_CACHE,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    static EVICTION_TOKENS: AtomicUsize = AtomicUsize::new(0);

    fn next_eviction_token() -> String {
        format!(
            "eviction-probe-token-{}",
            EVICTION_TOKENS.fetch_add(1, Ordering::SeqCst)
        )
    }

    #[test]
    fn auth_client_is_rebuilt_only_for_new_tokens() {
        let _guard = AUTH_CLIENT_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_auth_client_cache();

        build_auth_client("cache-probe-token-a").expect("клиент для первого токена");
        let before = auth_client_builds("cache-probe-token-a");

        build_auth_client("cache-probe-token-a").expect("клиент для того же токена");
        assert_eq!(
            auth_client_builds("cache-probe-token-a"),
            before,
            "повторный вызов с тем же токеном должен переиспользовать клиент"
        );

        build_auth_client("cache-probe-token-b").expect("клиент для нового токена");
        assert_eq!(
            auth_client_builds("cache-probe-token-b"),
            1,
            "новый токен должен собирать отдельный клиент"
        );
    }

    #[test]
    fn auth_client_cache_evicts_oldest_beyond_capacity() {
        let _guard = AUTH_CLIENT_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_auth_client_cache();

        let oldest = next_eviction_token();
        build_auth_client(&oldest).expect("первый токен в кеше");
        assert_eq!(auth_client_builds(&oldest), 1);
        for _ in 1..MAX_AUTH_CLIENT_CACHE {
            build_auth_client(&next_eviction_token()).expect("наполнение кеша");
        }

        let newest = next_eviction_token();
        build_auth_client(&newest).expect("токен сверх вместимости");

        build_auth_client(&oldest).expect("вытесненный токен собирается заново");
        assert_eq!(
            auth_client_builds(&oldest),
            2,
            "самый старый клиент должен вытесняться, а не накапливаться вечно"
        );
        build_auth_client(&newest).expect("свежий токен");
        assert_eq!(
            auth_client_builds(&newest),
            1,
            "свежий токен не должен вытесняться"
        );
    }
}
