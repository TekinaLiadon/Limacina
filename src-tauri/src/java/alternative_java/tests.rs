use super::*;

mod checksum_tests {
    use super::{ensure_https_url, verify_archive_checksum};
    use crate::test_support::{sha256_hex, sha512_hex, TempDir};

    #[tokio::test]
    async fn matching_sha256_keeps_archive() {
        let dir = TempDir::new("foo_sha256_ok");
        let archive = dir.0.join("jdk.tar.gz");
        let content = b"jdk archive";
        std::fs::write(&archive, content).expect("запись архива");

        verify_archive_checksum(&archive, &sha256_hex(content).to_uppercase(), "sha256")
            .await
            .expect("совпадающая контрольная сумма");

        assert!(
            archive.exists(),
            "проверенный архив остаётся для распаковки"
        );
    }

    #[tokio::test]
    async fn matching_sha512_keeps_archive() {
        let dir = TempDir::new("foo_sha512_ok");
        let archive = dir.0.join("jdk.tar.gz");
        let content = b"jdk archive";
        std::fs::write(&archive, content).expect("запись архива");

        verify_archive_checksum(&archive, &sha512_hex(content), "sha512")
            .await
            .expect("совпадающая контрольная сумма sha512");
    }

    #[tokio::test]
    async fn mismatched_checksum_removes_archive() {
        let dir = TempDir::new("foo_sha256_bad");
        let archive = dir.0.join("jdk.tar.gz");
        std::fs::write(&archive, b"corrupted archive").expect("запись архива");

        let result =
            verify_archive_checksum(&archive, &sha256_hex(b"expected archive"), "sha256").await;

        assert!(result.is_err(), "несовпадение контрольной суммы — ошибка");
        assert!(
            !archive.exists(),
            "архив с битой контрольной суммой удаляется"
        );
    }

    #[tokio::test]
    async fn unsupported_checksum_type_is_rejected() {
        let dir = TempDir::new("foo_checksum_type");
        let archive = dir.0.join("jdk.tar.gz");
        std::fs::write(&archive, b"jdk archive").expect("запись архива");

        let result = verify_archive_checksum(&archive, "deadbeef", "md5").await;

        assert!(
            result.is_err(),
            "неизвестный тип суммы не должен пропускаться"
        );
    }

    #[test]
    fn only_https_download_urls_are_allowed() {
        assert!(ensure_https_url(
            "https://api.foojay.io/disco/v3.0/ids/x/redirect",
            "архива Java"
        )
        .is_ok());
        assert!(ensure_https_url("http://example.com/jdk.tar.gz", "архива Java").is_err());
        assert!(ensure_https_url("ftp://example.com/jdk.tar.gz", "архива Java").is_err());
        assert!(ensure_https_url("not a url", "архива Java").is_err());
    }
}

mod foojay_json_tests {
    use serde::Deserialize;

    use super::super::foojay_json;
    use crate::utils::errors::LauncherError;
    use crate::utils::http::http_client;
    use crate::utils::http::MAX_JSON_BODY_BYTES;
    use mockito::Server;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Payload {
        value: u32,
    }

    #[tokio::test]
    async fn parses_successful_json_response() {
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/packages")
            .with_status(200)
            .with_body(r#"{"value": 7}"#)
            .create_async()
            .await;

        let payload: Payload = foojay_json(
            http_client().get(format!("{}/packages", server.url())),
            "Не удалось запросить пакеты у Foojay API",
            "ответ Foojay API",
        )
        .await
        .expect("успешный JSON разбирается");

        assert_eq!(payload, Payload { value: 7 });
    }

    #[tokio::test]
    async fn reports_send_failure_as_java_error_with_context() {
        let error = foojay_json::<Payload>(
            http_client().get("http://127.0.0.1:1/packages"),
            "Не удалось запросить пакет у Foojay API",
            "сведения о пакете Foojay",
        )
        .await
        .expect_err("недоступный Foojay API должен давать ошибку");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::Java(_))
            ),
            "ожидается Java-ошибка: {error:#}"
        );
        assert!(
            error
                .to_string()
                .contains("Не удалось запросить пакет у Foojay API"),
            "ошибка должна нести контекст запроса: {error}"
        );
    }

    #[tokio::test]
    async fn reports_status_failure_as_java_error() {
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/packages")
            .with_status(500)
            .with_body("boom")
            .create_async()
            .await;

        let error = foojay_json::<Payload>(
            http_client().get(format!("{}/packages", server.url())),
            "Не удалось запросить пакеты у Foojay API",
            "ответ Foojay API",
        )
        .await
        .expect_err("ошибочный статус Foojay API должен давать ошибку");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::Java(_))
            ),
            "ожидается Java-ошибка: {error:#}"
        );
        assert!(
            error.to_string().contains("Foojay API вернул ошибку"),
            "ошибка должна называть статусный отказ: {error}"
        );
    }

    #[tokio::test]
    async fn reports_parse_failure_as_java_error_with_parse_context() {
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/packages")
            .with_status(200)
            .with_body("не json")
            .create_async()
            .await;

        let error = foojay_json::<Payload>(
            http_client().get(format!("{}/packages", server.url())),
            "Не удалось запросить пакеты у Foojay API",
            "ответ Foojay API",
        )
        .await
        .expect_err("битый JSON должен давать ошибку");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::Java(_))
            ),
            "ожидается Java-ошибка: {error:#}"
        );
        assert!(
            error
                .to_string()
                .contains("Не удалось распарсить ответ Foojay API"),
            "ошибка должна нести контекст разбора: {error}"
        );
    }

    #[tokio::test]
    async fn passes_size_limit_error_through() {
        let mut server = Server::new_async().await;
        let oversized_body = "x".repeat((MAX_JSON_BODY_BYTES + 1) as usize);
        server
            .mock("GET", "/huge")
            .with_status(200)
            .with_body(oversized_body)
            .create_async()
            .await;

        let error = foojay_json::<Payload>(
            http_client().get(format!("{}/huge", server.url())),
            "Не удалось запросить пакеты у Foojay API",
            "ответ Foojay API",
        )
        .await
        .expect_err("тело сверх лимита должно отклоняться");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::SizeLimit(_))
            ),
            "SizeLimit должен проходить без обёртки в Java: {error:#}"
        );
        assert!(
            !error.to_string().contains("Не удалось распарсить"),
            "SizeLimit не должен превращаться в ошибку разбора: {error}"
        );
    }
}

mod validation_tests {
    use super::{ensure_distribution_supported, is_supported_archive_type};
    use crate::utils::env_info::ensure_safe_relative_path;

    #[test]
    fn archive_filter_matches_platform_extraction() {
        assert_eq!(
            is_supported_archive_type("zip"),
            cfg!(target_os = "windows"),
            "zip распаковывается только на Windows"
        );
        assert_eq!(
            is_supported_archive_type("tar.gz"),
            !cfg!(target_os = "windows"),
            "tar.gz распаковывается только вне Windows"
        );
        assert!(!is_supported_archive_type("tar.xz"));
        assert!(!is_supported_archive_type(""));
    }

    #[test]
    fn traversal_distribution_is_rejected() {
        let error = ensure_distribution_supported("../evil")
            .expect_err("дистрибутив с обходом пути должен быть отклонён");
        assert!(
            error.to_string().contains("Неизвестный дистрибутив"),
            "ошибка должна объяснять проблему: {error}"
        );
    }

    #[test]
    fn whitelisted_distribution_is_accepted() {
        assert!(ensure_distribution_supported("zulu").is_ok());
        assert!(ensure_distribution_supported("temurin").is_ok());
        assert!(ensure_distribution_supported("graalvm_community").is_ok());
    }

    #[test]
    fn traversal_java_version_is_rejected() {
        let error = ensure_safe_relative_path("../../evil", "версии Java")
            .expect_err("версия с обходом пути должна быть отклонена");
        assert!(
            error
                .to_string()
                .contains("Некорректное значение версии Java"),
            "ошибка должна объяснять проблему: {error}"
        );
        assert!(ensure_safe_relative_path("..\\evil", "версии Java").is_err());
    }

    #[test]
    fn normal_java_version_is_accepted() {
        assert!(ensure_safe_relative_path("21", "версии Java").is_ok());
        assert!(ensure_safe_relative_path("17.0.9+9", "версии Java").is_ok());
    }
}

mod download_steps_tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use mockito::Server;

    use super::{
        cancel_alt_java_download, download_alt_java, download_and_install_alt_java, CANCEL_FLAG,
        DOWNLOAD_ACTIVE,
    };
    use crate::test_support::{part_files_in, TempDir};
    use crate::utils::step_events::test_capture::{
        assert_single_terminal, captured_terminals, CaptureGuard, TerminalExpectation,
    };
    use crate::utils::step_events::StepChannel;

    const JAVA_ALT_DOWNLOAD_STEP: &str = super::JAVA_ALT_DOWNLOAD_STEP;
    const JAVA_ALT_EXTRACT_STEP: &str = super::JAVA_ALT_EXTRACT_STEP;

    fn test_archive_type() -> &'static str {
        if cfg!(target_os = "windows") {
            "zip"
        } else {
            "tar.gz"
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn test_archive_bytes() -> Vec<u8> {
        let dir = TempDir::new("alt_java_archive");
        let path = dir.0.join("jdk.tar.gz");
        crate::test_support::write_test_tar_gz(&path, "jdk-21-test", &[("bin/java", b"elf")]);
        std::fs::read(&path).expect("чтение тестового архива")
    }

    #[cfg(target_os = "windows")]
    fn test_archive_bytes() -> Vec<u8> {
        let dir = TempDir::new("alt_java_zip_src");
        let path = dir.0.join("jdk.zip");
        crate::test_support::write_test_zip(
            &path,
            &[
                ("jdk-21-test/bin/java", b"exe"),
                ("jdk-21-test/release", b"JAVA_HOME"),
            ],
        );
        std::fs::read(&path).expect("чтение тестового zip")
    }

    #[tokio::test]
    async fn cancel_before_start_aborts_download_without_part_or_extract() {
        let dir = TempDir::new("alt_java_cancel");
        let java_parent = dir.0.join("21");
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/jdk.bin")
            .with_status(200)
            .with_body("archive-bytes")
            .create_async()
            .await;

        let cancel = AtomicBool::new(true);
        let _capture = CaptureGuard::new();

        let result = download_and_install_alt_java(
            &cancel,
            &format!("{}/jdk.bin", server.url()),
            None,
            &java_parent,
            "zulu",
            test_archive_type(),
        )
        .await;

        let error = result.expect_err("отменённая загрузка должна возвращать ошибку");
        assert!(
            error.to_string().contains("Загрузка отменена"),
            "ошибка должна сообщать об отмене: {error}"
        );
        assert!(
            part_files_in(&java_parent).is_empty(),
            "part-файл должен быть удалён после отмены"
        );
        assert!(
            !java_parent.join("zulu").exists(),
            "папка дистрибутива не должна появляться при отмене"
        );
        assert!(
            !java_parent
                .join(format!("archive_zulu.{}", test_archive_type()))
                .exists(),
            "архив не должен оставаться при отмене"
        );
        assert_single_terminal(
            JAVA_ALT_DOWNLOAD_STEP,
            Some(StepChannel::Java),
            TerminalExpectation::Failed,
        );
        assert!(
            captured_terminals(JAVA_ALT_EXTRACT_STEP, Some(StepChannel::Java)).is_empty(),
            "шаг распаковки не должен начинаться при отмене скачивания"
        );
    }

    #[tokio::test]
    async fn download_error_emits_single_failed_terminal() {
        let dir = TempDir::new("alt_java_dl_err");
        let java_parent = dir.0.join("21");
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/jdk.bin")
            .with_status(200)
            .with_chunked_body(|writer| {
                writer.write_all(b"partial archive bytes")?;
                Err(std::io::Error::other("соединение оборвано"))
            })
            .create_async()
            .await;

        let cancel = AtomicBool::new(false);
        let _capture = CaptureGuard::new();

        let result = download_and_install_alt_java(
            &cancel,
            &format!("{}/jdk.bin", server.url()),
            None,
            &java_parent,
            "zulu",
            test_archive_type(),
        )
        .await;

        assert!(result.is_err(), "обрыв потока должен возвращать ошибку");
        assert!(
            !java_parent
                .join(format!("archive_zulu.{}", test_archive_type()))
                .exists(),
            "архив не должен оставаться после ошибки"
        );
        assert!(
            part_files_in(&java_parent).is_empty(),
            "part-файл должен быть удалён после ошибки"
        );
        assert!(
            !java_parent.join("zulu").exists(),
            "папка дистрибутива не должна появляться после ошибки"
        );
        assert_single_terminal(
            JAVA_ALT_DOWNLOAD_STEP,
            Some(StepChannel::Java),
            TerminalExpectation::Failed,
        );
    }

    #[tokio::test]
    async fn checksum_mismatch_emits_single_failed_terminal_and_removes_archive() {
        let dir = TempDir::new("alt_java_checksum_err");
        let java_parent = dir.0.join("21");
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/jdk.bin")
            .with_status(200)
            .with_body("archive-bytes")
            .create_async()
            .await;

        let cancel = AtomicBool::new(false);
        let _capture = CaptureGuard::new();

        let result = download_and_install_alt_java(
            &cancel,
            &format!("{}/jdk.bin", server.url()),
            Some(("deadbeef".to_string(), "sha256".to_string())),
            &java_parent,
            "zulu",
            test_archive_type(),
        )
        .await;

        assert!(result.is_err(), "несовпадение контрольной суммы — ошибка");
        assert!(
            !java_parent
                .join(format!("archive_zulu.{}", test_archive_type()))
                .exists(),
            "архив с битой контрольной суммой удаляется"
        );
        assert_single_terminal(
            JAVA_ALT_DOWNLOAD_STEP,
            Some(StepChannel::Java),
            TerminalExpectation::Failed,
        );
    }

    #[tokio::test]
    async fn cancelled_then_reset_download_installs_fully() {
        let dir = TempDir::new("alt_java_reset");
        let java_parent = dir.0.join("21");
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/jdk.bin")
            .with_status(200)
            .with_body(test_archive_bytes())
            .expect(2)
            .create_async()
            .await;

        let cancel = AtomicBool::new(true);
        let first_capture = CaptureGuard::new();
        let first = download_and_install_alt_java(
            &cancel,
            &format!("{}/jdk.bin", server.url()),
            None,
            &java_parent,
            "zulu",
            test_archive_type(),
        )
        .await;
        assert!(
            first.is_err(),
            "первая попытка с выставленным флагом отменяется"
        );
        assert_single_terminal(
            JAVA_ALT_DOWNLOAD_STEP,
            Some(StepChannel::Java),
            TerminalExpectation::Failed,
        );
        drop(first_capture);

        cancel.store(false, Ordering::Relaxed);
        let second_capture = CaptureGuard::new();
        let second = download_and_install_alt_java(
            &cancel,
            &format!("{}/jdk.bin", server.url()),
            None,
            &java_parent,
            "zulu",
            test_archive_type(),
        )
        .await;
        let exe = second.expect("повторная загрузка после сброса флага проходит");

        assert_eq!(
            exe,
            java_parent.join("zulu").join("bin").join("java"),
            "Java устанавливается в папку дистрибутива"
        );
        assert!(
            !java_parent
                .join(format!("archive_zulu.{}", test_archive_type()))
                .exists(),
            "архив удаляется после установки"
        );
        assert!(
            !java_parent.join("staging_zulu").exists(),
            "staging-папка удаляется после установки"
        );
        assert_single_terminal(
            JAVA_ALT_DOWNLOAD_STEP,
            Some(StepChannel::Java),
            TerminalExpectation::Finished { skipped: false },
        );
        assert_single_terminal(
            JAVA_ALT_EXTRACT_STEP,
            Some(StepChannel::Java),
            TerminalExpectation::Finished { skipped: false },
        );
        drop(second_capture);
    }

    static GLOBAL_STATE_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[tokio::test]
    async fn cancel_reports_active_download_and_sets_flag() {
        let _state_lock = GLOBAL_STATE_TEST_LOCK.lock().await;
        CANCEL_FLAG.store(false, Ordering::Relaxed);
        DOWNLOAD_ACTIVE.store(true, Ordering::Relaxed);

        assert!(
            cancel_alt_java_download(),
            "при активной загрузке команда возвращает true"
        );
        assert!(
            CANCEL_FLAG.load(Ordering::Relaxed),
            "флаг отмены выставляется"
        );

        DOWNLOAD_ACTIVE.store(false, Ordering::Relaxed);
        CANCEL_FLAG.store(false, Ordering::Relaxed);

        assert!(
            !cancel_alt_java_download(),
            "без активной загрузки команда возвращает false"
        );
        assert!(
            CANCEL_FLAG.load(Ordering::Relaxed),
            "флаг выставляется и без активной загрузки — сброс произойдёт на старте следующей загрузки"
        );

        CANCEL_FLAG.store(false, Ordering::Relaxed);
    }

    #[tokio::test]
    async fn concurrent_download_is_rejected_without_resetting_cancel_flag() {
        let _state_lock = GLOBAL_STATE_TEST_LOCK.lock().await;
        DOWNLOAD_ACTIVE.store(true, Ordering::Relaxed);
        CANCEL_FLAG.store(true, Ordering::Relaxed);

        let result = download_alt_java("zulu", None, "1.20.1").await;

        let error = result.expect_err("второй запуск при активной загрузке отклоняется");
        assert!(
            error.to_string().contains("уже выполняются"),
            "ошибка должна сообщать о выполняющейся операции: {error}"
        );
        assert!(
            DOWNLOAD_ACTIVE.load(Ordering::Relaxed),
            "активная загрузка первой операции не сбрасывается"
        );
        assert!(
            CANCEL_FLAG.load(Ordering::Relaxed),
            "отклонённый запуск не должен сбрасывать флаг отмены активной загрузки"
        );

        DOWNLOAD_ACTIVE.store(false, Ordering::Relaxed);
        CANCEL_FLAG.store(false, Ordering::Relaxed);
    }

    #[tokio::test]
    async fn cancel_during_extract_removes_staging_and_archive() {
        use crate::java::install_java_archive;

        let dir = TempDir::new("alt_java_cancel_extract");
        let java_parent = dir.0.join("21");
        std::fs::create_dir_all(&java_parent).expect("создание папки Java");
        let archive_path = java_parent.join(format!("archive_zulu.{}", test_archive_type()));
        std::fs::write(&archive_path, test_archive_bytes()).expect("запись архива");

        let cancel = AtomicBool::new(true);
        let result = install_java_archive(&java_parent, &archive_path, "zulu", Some(&cancel)).await;

        let error = result.expect_err("отмена в фазе распаковки должна прерывать установку");
        assert!(
            error.to_string().contains("Загрузка отменена"),
            "ошибка должна сообщать об отмене: {error}"
        );
        assert!(
            !java_parent.join("staging_zulu").exists(),
            "staging-папка удаляется после отмены распаковки"
        );
        assert!(
            !java_parent.join("zulu").exists(),
            "папка дистрибутива не появляется после отмены распаковки"
        );
        assert!(
            !archive_path.exists(),
            "архив удаляется после отмены распаковки"
        );
    }
}
