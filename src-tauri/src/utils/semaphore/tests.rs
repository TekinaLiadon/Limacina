use super::*;

mod retry_classification_tests {
    use super::{is_retryable_failure, retry_delay};
    use crate::utils::errors::LauncherError;
    use anyhow::anyhow;

    pub(super) fn http_status(status: u16) -> anyhow::Error {
        LauncherError::HttpStatus {
            status,
            message: format!("статус {status}"),
        }
        .into()
    }

    #[test]
    fn retries_network_failures_and_server_errors() {
        for error in [
            LauncherError::Download("обрыв соединения".to_string()).into(),
            LauncherError::LauncherServer("Не удалось отправить запрос".to_string()).into(),
            http_status(429),
            http_status(500),
            http_status(502),
            http_status(503),
        ] {
            assert!(
                is_retryable_failure(&error),
                "сетевые ошибки, 429 и 5xx должны ретраиться: {error:?}"
            );
        }
    }

    #[test]
    fn does_not_retry_deterministic_failures() {
        for error in [
            http_status(404),
            http_status(403),
            http_status(401),
            LauncherError::HashMismatch("хеш не совпал".to_string()).into(),
            LauncherError::DiskIo("диск переполнен".to_string()).into(),
            LauncherError::ManifestParse("битый манифест".to_string()).into(),
            LauncherError::GameDownload("JAR файл не существует".to_string()).into(),
            anyhow!("неизвестная ошибка без типа"),
        ] {
            assert!(
                !is_retryable_failure(&error),
                "детерминированные ошибки не должны ретраиться: {error:?}"
            );
        }
    }

    #[test]
    fn classification_sees_through_contexts() {
        let wrapped = anyhow!(LauncherError::HttpStatus {
            status: 404,
            message: "нет файла".to_string()
        })
        .context("Не удалось скачать файл");
        assert!(!is_retryable_failure(&wrapped));

        let wrapped_network = anyhow!(LauncherError::Download("таймаут".to_string()))
            .context("Не удалось скачать файл");
        assert!(is_retryable_failure(&wrapped_network));

        let wrapped_rate_limit = anyhow!(LauncherError::HttpStatus {
            status: 429,
            message: "слишком много запросов".to_string()
        })
        .context("Не удалось скачать файл");
        assert!(is_retryable_failure(&wrapped_rate_limit));
    }

    #[test]
    fn retry_delay_stays_within_half_base_bounds() {
        for url in [
            "mods/a.jar",
            "configs/settings.json",
            "assets/indexes/1.json",
        ] {
            for attempt in 1..=3 {
                let base_ms = 1000_u64 * 2_u64.pow(attempt as u32);
                let delay = retry_delay(attempt, url);
                assert!(
                    delay.as_millis() >= u128::from(base_ms / 2)
                        && delay.as_millis() < u128::from(base_ms),
                    "задержка {attempt} для {url} должна быть в [base/2, base): {delay:?}"
                );
            }
        }
    }

    #[test]
    fn retry_delay_jitter_spreads_across_urls() {
        let urls: Vec<String> = (0..24)
            .map(|index| format!("mods/file-{index}.jar"))
            .collect();
        let delays: Vec<u64> = urls
            .iter()
            .map(|url| retry_delay(1, url).as_millis() as u64)
            .collect();
        let distinct: std::collections::HashSet<u64> = delays.iter().copied().collect();
        assert!(
            distinct.len() > 1,
            "джиттер должен разводить одновременные повторы, а не давать одну задержку: {delays:?}"
        );
    }
}

mod semaphore_core_tests {
    use super::retry_classification_tests::http_status;
    use super::{semaphore_core, SemaphoreInfo};
    use crate::test_support::LauncherDirGuard;
    use crate::utils::errors::LauncherError;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn info(url: &str, dest: &str) -> SemaphoreInfo {
        SemaphoreInfo {
            url: url.to_string(),
            dest: PathBuf::from(dest),
        }
    }

    #[tokio::test]
    async fn downloads_all_files_and_reports_done_per_file() {
        let guard = LauncherDirGuard::acquire("semaphore_ok").await;
        let base = guard.root().to_path_buf();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let done = Arc::new(AtomicUsize::new(0));
        let done_counter = Arc::clone(&done);

        let futures = semaphore_core(
            base.clone(),
            vec![info("u1", "a.txt"), info("u2", "sub/b.txt")],
            move |url, dest| {
                counter.fetch_add(1, Ordering::Relaxed);
                async move {
                    if let Some(parent) = dest.parent() {
                        tokio::fs::create_dir_all(parent).await.unwrap();
                    }
                    tokio::fs::write(&dest, url.as_bytes()).await.unwrap();
                    Ok(())
                }
            },
            Some(move |_url: &str| {
                done_counter.fetch_add(1, Ordering::Relaxed);
            }),
        );
        let results = futures::future::join_all(futures).await;

        assert!(results.iter().all(|result| result.is_ok()));
        assert_eq!(calls.load(Ordering::Relaxed), 2, "по одной попытке на файл");
        assert_eq!(
            done.load(Ordering::Relaxed),
            2,
            "on_done вызывается на каждый успех"
        );
        assert_eq!(
            tokio::fs::read_to_string(base.join("a.txt")).await.unwrap(),
            "u1"
        );
        assert_eq!(
            tokio::fs::read_to_string(base.join("sub/b.txt"))
                .await
                .unwrap(),
            "u2"
        );
    }

    #[tokio::test]
    async fn non_retryable_failure_stops_after_single_attempt() {
        let guard = LauncherDirGuard::acquire("semaphore_fatal").await;
        let base = guard.root().to_path_buf();
        let attempts = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&attempts);

        let futures = semaphore_core(
            base,
            vec![info("u1", "a.txt"), info("u2", "b.txt")],
            move |url, _dest| {
                counter.fetch_add(1, Ordering::Relaxed);
                let url = url.clone();
                async move { Err(http_status_failing(&url)) }
            },
            None::<fn(&str)>,
        );
        let results = futures::future::join_all(futures).await;

        assert_eq!(results.len(), 2);
        assert!(
            results.iter().all(|result| result.is_err()),
            "фатальные ошибки не должны ретраиться"
        );
        assert_eq!(
            attempts.load(Ordering::Relaxed),
            2,
            "одна попытка на файл без повторов"
        );
    }

    fn http_status_failing(url: &str) -> anyhow::Error {
        let _ = url;
        http_status(404)
    }

    #[tokio::test]
    async fn exhausted_retries_mention_attempt_count() {
        let guard = LauncherDirGuard::acquire("semaphore_exhausted").await;
        let base = guard.root().to_path_buf();

        let futures = semaphore_core(
            base,
            vec![info("u1", "a.txt")],
            move |_url, _dest| async move {
                Err::<(), anyhow::Error>(
                    LauncherError::Download("обрыв соединения".to_string()).into(),
                )
            },
            None::<fn(&str)>,
        );
        let results = futures::future::join_all(futures).await;

        let error = results
            .into_iter()
            .next()
            .expect("результат скачивания")
            .expect_err("исчерпание попыток должно давать ошибку");
        assert!(
            error.to_string().contains("после 4 попыток"),
            "ошибка должна называть число попыток: {error}"
        );
        assert!(
            error
                .chain()
                .any(|cause| cause.to_string().contains("обрыв соединения")),
            "исходная ошибка должна сохраниться в цепочке: {error:#}"
        );
    }
}

#[tokio::test]
async fn boxed_download_fn_adapts_owned_inputs_and_errors() {
    let dir = crate::test_support::TempDir::new("boxed_download_fn");
    let dest = dir.0.join("file.bin");
    let download = boxed_download_fn(|url, dest| async move {
        std::fs::write(&dest, url.as_bytes()).map_err(anyhow::Error::from)
    });
    download("https://example.test/a.jar".to_string(), dest.clone())
        .await
        .expect("адаптированное скачивание");
    assert_eq!(
        std::fs::read(&dest).expect("запись"),
        b"https://example.test/a.jar"
    );

    let failing = boxed_download_fn(|_, _| async { Err(anyhow::Error::msg("сбой")) });
    let error = failing("url".to_string(), dest)
        .await
        .expect_err("ошибка должна пробрасываться");
    assert_eq!(error.to_string(), "сбой");
}
