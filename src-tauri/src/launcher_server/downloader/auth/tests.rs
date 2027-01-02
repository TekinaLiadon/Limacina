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
