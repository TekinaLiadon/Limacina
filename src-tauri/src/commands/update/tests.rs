use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use anyhow::Result;
use mockito::Server;

use super::{
    begin_apply_update, decide_auto_target, ensure_not_current, ensure_server_release_matches,
    probe_launcher_server, resolve_target_version, with_timeout, AutoDecision, UpdateApplyGuard,
    APPLY_CHECK_TIMEOUT_MESSAGE, APPLY_DOWNLOAD_TIMEOUT_MESSAGE, APPLY_UPDATE_IN_PROGRESS,
};
use crate::updater::UpdateRelease;
use crate::utils::errors::LauncherError;
use crate::utils::http::http_client;

static APPLY_FLAG_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn releases(versions: &[&str]) -> Vec<UpdateRelease> {
    versions
        .iter()
        .map(|v| UpdateRelease {
            version: (*v).to_string(),
            platforms: Vec::new(),
        })
        .collect()
}

#[tokio::test]
async fn begin_apply_update_rejects_reentry_and_releases_on_drop() {
    let _flag_lock = APPLY_FLAG_LOCK.lock().await;

    let guard = begin_apply_update().expect("первый запуск должен захватывать флаг");
    let error =
        begin_apply_update().expect_err("повторный запуск во время установки должен отклоняться");
    assert!(
        error.to_string().contains("уже устанавливается"),
        "ошибка должна объяснять повторный запуск: {error}"
    );
    drop(guard);

    let second = begin_apply_update().expect("после снятия guard запуск снова возможен");
    drop(second);
    assert!(
        !APPLY_UPDATE_IN_PROGRESS.load(Ordering::Relaxed),
        "флаг должен сниматься guard'ом"
    );
}

#[test]
fn ensure_not_current_rejects_current_version() {
    let error = ensure_not_current("1.2.3", "1.2.3")
        .expect_err("уже установленная версия должна отклоняться");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::Update(_))
        ),
        "ожидается ошибка Update: {error:#}"
    );
    assert!(
        error.to_string().contains("уже установлена"),
        "ошибка должна называть причину: {error}"
    );
}

#[test]
fn resolve_target_version_rejects_version_missing_on_server() {
    let error = resolve_target_version("9.9.9", &releases(&["1.2.3"]))
        .expect_err("версия вне списка сервера должна отклоняться");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::UpdateVersionMissing(v)) if v == "9.9.9"
        ),
        "ожидается UpdateVersionMissing: {error:#}"
    );
}

#[test]
fn resolve_target_version_accepts_listed_version() {
    let target = resolve_target_version("1.2.3", &releases(&["1.2.3", "1.1.0"]))
        .expect("версия из списка принимается");
    assert_eq!(target, "1.2.3");
}

#[test]
fn decide_auto_target_skips_missing_and_not_newer_offers() {
    assert!(
        matches!(decide_auto_target(None, "1.0.0"), AutoDecision::NoUpdate),
        "без предложения сервера обновление не требуется"
    );
    assert!(
        matches!(
            decide_auto_target(Some("1.0.0"), "1.0.0"),
            AutoDecision::NotNewer(v) if v == "1.0.0"
        ),
        "равная версия не новее текущей"
    );
    assert!(
        matches!(
            decide_auto_target(Some("0.9.0"), "1.0.0"),
            AutoDecision::NotNewer(v) if v == "0.9.0"
        ),
        "старшая предложенная версия не новее текущей"
    );
    assert!(
        matches!(
            decide_auto_target(Some("1.1.0"), "1.0.0"),
            AutoDecision::Target(v) if v == "1.1.0"
        ),
        "более новая версия должна становиться целью"
    );
}

#[test]
fn ensure_server_release_matches_requires_exact_version() {
    ensure_server_release_matches("1.2.3", "1.2.3").expect("совпадающий релиз принимается");
    let error = ensure_server_release_matches("1.2.4", "1.2.3")
        .expect_err("релиз не той версии должен отклоняться");
    assert!(
        error.to_string().contains("вместо"),
        "ошибка должна называть обе версии: {error}"
    );
}

#[tokio::test]
async fn hung_server_times_out_releases_guard_and_allows_retry() {
    let _flag_lock = APPLY_FLAG_LOCK.lock().await;
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/hang")
        .with_chunked_body(|writer| {
            writer.write_all(b"partial")?;
            std::thread::sleep(Duration::from_secs(2));
            Ok(())
        })
        .create_async()
        .await;
    server
        .mock("GET", "/ok")
        .with_status(200)
        .with_body("done")
        .create_async()
        .await;

    assert!(!APPLY_UPDATE_IN_PROGRESS.load(Ordering::Relaxed));
    assert!(!APPLY_UPDATE_IN_PROGRESS.swap(true, Ordering::Relaxed));
    let guard = UpdateApplyGuard;

    let started = Instant::now();
    let error = with_timeout(
        Duration::from_millis(300),
        APPLY_CHECK_TIMEOUT_MESSAGE,
        async {
            let response = http_client()
                .get(format!("{}/hang", server.url()))
                .send()
                .await?;
            response.text().await?;
            Ok(())
        },
    )
    .await
    .expect_err("зависший ответ должен обрываться по таймауту");

    drop(guard);

    assert!(
        started.elapsed() < Duration::from_secs(1),
        "таймаут должен сработать раньше паузы сервера: {:?}",
        started.elapsed()
    );
    let text = error.to_string();
    assert!(
        text.contains("Проверка обновлений прервана: истекло время ожидания"),
        "ошибка должна называть таймаут по-русски: {text}"
    );
    assert!(
        !APPLY_UPDATE_IN_PROGRESS.load(Ordering::Relaxed),
        "guard должен сниматься после таймаута"
    );

    let retried = with_timeout(Duration::from_secs(5), APPLY_CHECK_TIMEOUT_MESSAGE, async {
        let response = http_client()
            .get(format!("{}/ok", server.url()))
            .send()
            .await?;
        response.text().await?;
        Ok(())
    })
    .await;
    assert!(
        retried.is_ok(),
        "повторная попытка должна проходить без перезапуска: {retried:?}"
    );
}

#[tokio::test]
async fn probe_launcher_server_succeeds_on_200() {
    let mut server = Server::new_async().await;
    let mock = server
        .mock("GET", "/v1/launcher/health")
        .with_status(200)
        .with_body("ok")
        .create_async()
        .await;

    assert!(
        probe_launcher_server(&server.url(), Duration::from_secs(5)).await,
        "2xx-ответ должен считаться доступностью"
    );
    mock.assert_async().await;
}

#[tokio::test]
async fn probe_launcher_server_fails_on_http_error() {
    let mut not_found = Server::new_async().await;
    let mock404 = not_found
        .mock("GET", "/v1/launcher/health")
        .with_status(404)
        .create_async()
        .await;
    assert!(
        !probe_launcher_server(&not_found.url(), Duration::from_secs(5)).await,
        "404 не должен считаться доступностью"
    );
    mock404.assert_async().await;

    let mut internal = Server::new_async().await;
    let mock500 = internal
        .mock("GET", "/v1/launcher/health")
        .with_status(500)
        .create_async()
        .await;
    assert!(
        !probe_launcher_server(&internal.url(), Duration::from_secs(5)).await,
        "500 не должен считаться доступностью"
    );
    mock500.assert_async().await;

    let mut throttled = Server::new_async().await;
    let mock429 = throttled
        .mock("GET", "/v1/launcher/health")
        .with_status(429)
        .create_async()
        .await;
    assert!(
        !probe_launcher_server(&throttled.url(), Duration::from_secs(5)).await,
        "429 не должен считаться доступностью"
    );
    mock429.assert_async().await;
}

#[tokio::test]
async fn probe_launcher_server_fails_on_timeout() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/v1/launcher/health")
        .with_status(200)
        .with_chunked_body(|writer| {
            writer.write_all(b"partial")?;
            std::thread::sleep(Duration::from_secs(2));
            Ok(())
        })
        .create_async()
        .await;

    let started = Instant::now();
    assert!(
        !probe_launcher_server(&server.url(), Duration::from_millis(300)).await,
        "зависшее тело должно обрываться по таймауту пробы"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "таймаут пробы должен сработать раньше паузы сервера: {:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn probe_launcher_server_fails_on_connection_refused() {
    assert!(
        !probe_launcher_server("http://127.0.0.1:1", Duration::from_secs(5)).await,
        "connection refused должен считаться недоступностью"
    );
}

#[tokio::test]
async fn with_timeout_preserves_fast_results_and_inner_errors() {
    let value = with_timeout(
        Duration::from_millis(200),
        APPLY_DOWNLOAD_TIMEOUT_MESSAGE,
        async { Ok(7) },
    )
    .await
    .expect("быстрый результат проходит насквозь");
    assert_eq!(value, 7);

    let inner = with_timeout(
        Duration::from_millis(200),
        APPLY_DOWNLOAD_TIMEOUT_MESSAGE,
        async { Err(anyhow::anyhow!("внутренняя ошибка")) as Result<()> },
    )
    .await
    .expect_err("внутренняя ошибка должна пробрасываться без обёртки");
    assert_eq!(inner.to_string(), "внутренняя ошибка");
}

#[tokio::test]
async fn probe_launcher_server_fails_on_oversized_health_body() {
    let mut server = Server::new_async().await;
    server
        .mock("GET", "/v1/launcher/health")
        .with_status(200)
        .with_body("ok ".repeat(32 * 1024))
        .create_async()
        .await;

    assert!(
        !probe_launcher_server(&server.url(), Duration::from_secs(5)).await,
        "health-тело сверх 64 КиБ не должно считаться доступностью"
    );
}
