use super::*;

mod hash_kind_tests {
    use super::HashKind::Sha1;
    use crate::test_support::{sha1_hex, LauncherDirGuard};

    #[tokio::test]
    async fn matches_is_case_insensitive() {
        let dir = LauncherDirGuard::acquire("hash_kind_case").await;
        let path = dir.project_dir("Cordelia").join("a.txt");
        tokio::fs::create_dir_all(path.parent().unwrap())
            .await
            .unwrap();
        tokio::fs::write(&path, b"content").await.unwrap();

        let uppercase = sha1_hex(b"content").to_uppercase();
        assert!(
            Sha1.matches(&path, &uppercase)
                .await
                .expect("проверка хеша"),
            "uppercase-хеш из сети не должен вызывать вечную перекачку"
        );
        assert!(!Sha1
            .matches(&path, "0000000000000000000000000000000000000000")
            .await
            .expect("проверка несовпадающего хеша"));
    }
}

mod integrity_target_tests {
    use super::*;

    #[test]
    fn sha1_url_sets_sha1_kind_and_url_download() {
        let target = IntegrityTarget::sha1_url(
            PathBuf::from("libraries/a.jar"),
            "abc123",
            "https://example.test/a.jar".to_string(),
        );

        assert_eq!(target.rel_path, PathBuf::from("libraries/a.jar"));
        assert_eq!(target.hash, "abc123");
        assert!(matches!(target.hash_kind, HashKind::Sha1));
        assert!(matches!(
            &target.download,
            TargetDownload::Url(url) if url == "https://example.test/a.jar"
        ));
    }

    #[test]
    fn sha1_url_preserves_empty_hash_and_url() {
        let target = IntegrityTarget::sha1_url(PathBuf::from("loader.jar"), "", String::new());

        assert_eq!(target.rel_path, PathBuf::from("loader.jar"));
        assert!(target.hash.is_empty());
        assert!(matches!(target.hash_kind, HashKind::Sha1));
        assert!(matches!(&target.download, TargetDownload::Url(url) if url.is_empty()));
    }

    #[test]
    fn sha1_launcher_uses_key_for_rel_path_and_download() {
        let target = IntegrityTarget::sha1_launcher("mods/a.jar", "def456");

        assert_eq!(target.rel_path, PathBuf::from("mods/a.jar"));
        assert_eq!(target.hash, "def456");
        assert!(matches!(target.hash_kind, HashKind::Sha1));
        assert!(matches!(
            &target.download,
            TargetDownload::LauncherServer { key } if key == "mods/a.jar"
        ));
    }

    #[test]
    fn sha1_launcher_preserves_empty_hash() {
        let target = IntegrityTarget::sha1_launcher("config/file.json", "");

        assert_eq!(target.rel_path, PathBuf::from("config/file.json"));
        assert!(target.hash.is_empty());
        assert!(matches!(target.hash_kind, HashKind::Sha1));
        assert!(matches!(
            &target.download,
            TargetDownload::LauncherServer { key } if key == "config/file.json"
        ));
    }
}

mod scan_targets_tests {
    use super::*;
    use crate::test_support::{integrity_url_target, sha1_hex, LauncherDirGuard};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    #[tokio::test]
    async fn hashes_files_concurrently_and_reports_outcomes() {
        let dir = LauncherDirGuard::acquire("scan_concurrent").await;
        let base = dir.project_dir("Cordelia");
        tokio::fs::create_dir_all(base.join("assets/objects"))
            .await
            .unwrap();

        let mut targets = Vec::new();
        for index in 0..8u32 {
            let rel = format!("assets/objects/{index}.bin");
            let content = format!("content {index}");
            tokio::fs::write(base.join(&rel), content.as_bytes())
                .await
                .unwrap();
            targets.push(integrity_url_target(
                &rel,
                &sha1_hex(content.as_bytes()),
                "http://127.0.0.1:1/asset".to_string(),
            ));
        }
        tokio::fs::write(base.join("assets/objects/0.bin"), b"corrupted")
            .await
            .unwrap();

        let in_flight = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let current = Arc::clone(&in_flight);
        let peak_counter = Arc::clone(&peak);

        let outcome = scan_targets(
            &base,
            &StepHandle::start("scan", "Тест"),
            targets,
            |target| Some(target.hash.clone()),
            move |kind, path, expected| {
                let current = Arc::clone(&current);
                let peak_counter = Arc::clone(&peak_counter);
                async move {
                    let now = current.fetch_add(1, Ordering::SeqCst) + 1;
                    peak_counter.fetch_max(now, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    current.fetch_sub(1, Ordering::SeqCst);
                    kind.matches(&path, &expected).await
                }
            },
        )
        .await;

        assert_eq!(
            outcome.broken.len(),
            1,
            "повреждённый файл должен попасть в broken: {:?}",
            outcome
                .broken
                .iter()
                .map(|target| target.rel_path.clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            outcome.broken[0].rel_path,
            PathBuf::from("assets/objects/0.bin")
        );
        assert_eq!(outcome.missing, 0);
        assert!(outcome.failed.is_empty());
        assert!(
            peak.load(Ordering::SeqCst) > 1,
            "хеши должны считаться параллельно, пик одновременных проверок: {}",
            peak.load(Ordering::SeqCst)
        );
        assert!(
            !base.join("assets/objects/0.bin").exists(),
            "повреждённый файл удаляется перед перекачкой"
        );
        assert!(base.join("assets/objects/1.bin").exists());
    }
}

mod ensure_files_tests {
    use super::*;
    use crate::test_support::{integrity_url_target, sha1_hex, LauncherDirGuard, MockEnv};
    use crate::utils::install_manifest::InstallManifest;
    use mockito::Server;

    const ZERO_SHA1: &str = "0000000000000000000000000000000000000000";

    async fn mock_and_ensure(
        server: &mut Server,
        mock_path: &str,
        body: &[u8],
        dir: &LauncherDirGuard,
        rel: &str,
    ) -> Result<IntegrityReport> {
        server
            .mock("GET", mock_path)
            .with_status(200)
            .with_body(body)
            .create_async()
            .await;
        let target =
            integrity_url_target(rel, &sha1_hex(body), format!("{}{mock_path}", server.url()));
        ensure_files(
            &StepHandle::start("install", "Тест"),
            &dir.project_dir("Cordelia"),
            "Cordelia",
            vec![target],
        )
        .await
    }

    async fn ensure_broken_target(
        dir: &LauncherDirGuard,
        rel: &str,
        url: String,
    ) -> Result<IntegrityReport> {
        let target = integrity_url_target(rel, ZERO_SHA1, url);
        ensure_files(
            &StepHandle::start("install", "Тест"),
            &dir.project_dir("Cordelia"),
            "Cordelia",
            vec![target],
        )
        .await
    }

    #[tokio::test]
    async fn downloads_missing_file_without_recording_source_hash() {
        let MockEnv { dir, mut server } = MockEnv::acquire("ensure_ok").await;
        let body = b"library bytes".to_vec();

        let report = mock_and_ensure(&mut server, "/libs/a.jar", &body, &dir, "libraries/a.jar")
            .await
            .expect("установка файлов");

        assert_eq!(report.repaired, 1);
        assert!(report.failed.is_empty());
        assert_eq!(
            std::fs::read(dir.project_dir("Cordelia").join("libraries/a.jar")).unwrap(),
            body
        );

        let installed = load_install_manifest("Cordelia").await.expect("манифест");
        assert!(
            installed.files.is_empty(),
            "файл с исходным хешем не должен попадать в install-манифест: {:?}",
            installed.files
        );
    }

    #[tokio::test]
    async fn prunes_stale_entries_for_source_hashed_targets() {
        let MockEnv { dir, mut server } = MockEnv::acquire("ensure_prune").await;
        let body = b"library bytes".to_vec();
        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("libraries")).expect("каталог libraries");
        std::fs::write(base.join("libraries/a.jar"), &body).expect("целый файл");

        let mut stale = InstallManifest::default();
        merge_installed(&mut stale, "libraries/a.jar", &sha1_hex(&body));
        merge_installed(
            &mut stale,
            "libraries/installer.jar",
            "recorded-by-installer",
        );
        super::persist_install_manifest("Cordelia", &stale)
            .await
            .expect("исходный манифест");

        server
            .mock("GET", "/libs/a.jar")
            .with_status(200)
            .with_body(body.clone())
            .create_async()
            .await;
        let report = ensure_files(
            &StepHandle::start("install", "Тест"),
            &base,
            "Cordelia",
            vec![integrity_url_target(
                "libraries/a.jar",
                &sha1_hex(&body),
                format!("{}/libs/a.jar", server.url()),
            )],
        )
        .await
        .expect("установка по целым файлам");

        assert_eq!(report.broken, 0);
        let installed = load_install_manifest("Cordelia").await.expect("манифест");
        assert!(
            !installed.files.contains_key("libraries/a.jar"),
            "запись с исходным хешем должна вычищаться: {:?}",
            installed.files
        );
        assert_eq!(
            installed.files.get("libraries/installer.jar"),
            Some(&"recorded-by-installer".to_string()),
            "записи файлов без источника хеша должны сохраняться"
        );
    }

    #[tokio::test]
    async fn flags_and_deletes_file_with_mismatched_hash() {
        let MockEnv { dir, mut server } = MockEnv::acquire("ensure_bad_hash").await;
        server
            .mock("GET", "/libs/a.jar")
            .with_status(200)
            .with_body("corrupt bytes")
            .create_async()
            .await;

        let report = ensure_broken_target(
            &dir,
            "libraries/a.jar",
            format!("{}/libs/a.jar", server.url()),
        )
        .await
        .expect("отчёт установки");

        assert_eq!(report.repaired, 0);
        assert_eq!(report.failed, vec!["libraries/a.jar"]);
        assert!(
            !dir.project_dir("Cordelia").join("libraries/a.jar").exists(),
            "битый файл должен быть удалён"
        );
    }

    #[tokio::test]
    async fn unreadable_file_is_reported_without_deletion() {
        let dir = LauncherDirGuard::acquire("ensure_unreadable").await;
        let base = dir.project_dir("Cordelia");
        let target_path = base.join("libraries/a.jar");
        std::fs::create_dir_all(&target_path).expect("создание непрочитываемого «файла»");

        let report = ensure_broken_target(
            &dir,
            "libraries/a.jar",
            "https://invalid.example.test/libs/a.jar".to_string(),
        )
        .await
        .expect("отчёт установки");

        assert_eq!(report.repaired, 0);
        assert_eq!(report.failed, vec!["libraries/a.jar".to_string()]);
        assert!(
            target_path.exists(),
            "ошибка чтения не должна приводить к удалению файла"
        );
    }

    #[tokio::test]
    async fn records_hash_when_source_has_no_hash() {
        let MockEnv { dir, mut server } = MockEnv::acquire("ensure_no_hash").await;
        let body = b"installer bytes".to_vec();
        server
            .mock("GET", "/installer.jar")
            .with_status(200)
            .with_body(body.clone())
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        let target = integrity_url_target(
            "installer.jar",
            "",
            format!("{}/installer.jar", server.url()),
        );

        let report = ensure_files(
            &StepHandle::start("install", "Тест"),
            &base,
            "Cordelia",
            vec![target],
        )
        .await
        .expect("установка файла без хеша");

        assert_eq!(report.repaired, 1);
        assert!(report.failed.is_empty());

        let installed = load_install_manifest("Cordelia").await.expect("манифест");
        assert_eq!(installed.files.get("installer.jar"), Some(&sha1_hex(&body)));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn undeletable_broken_file_fails_instead_of_silent_record() {
        use std::os::unix::fs::PermissionsExt;

        let dir = LauncherDirGuard::acquire("ensure_undeletable").await;
        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("libraries")).expect("каталог libraries");
        let target_path = base.join("libraries/installer.jar");
        std::fs::write(&target_path, b"stale bytes").expect("битый файл");

        let stale_hash = sha1_hex(b"old installer");
        let mut seeded = InstallManifest::default();
        merge_installed(&mut seeded, "libraries/installer.jar", &stale_hash);
        super::persist_install_manifest("Cordelia", &seeded)
            .await
            .expect("исходный манифест");

        std::fs::set_permissions(
            base.join("libraries"),
            std::fs::Permissions::from_mode(0o500),
        )
        .expect("каталог без права на запись");

        let target = integrity_url_target(
            "libraries/installer.jar",
            "",
            "https://invalid.example.test/installer.jar".to_string(),
        );
        let report = ensure_files(
            &StepHandle::start("install", "Тест"),
            &base,
            "Cordelia",
            vec![target],
        )
        .await
        .expect("отчёт установки");

        std::fs::set_permissions(
            base.join("libraries"),
            std::fs::Permissions::from_mode(0o755),
        )
        .expect("восстановление прав");

        assert_eq!(
            report.failed,
            vec!["libraries/installer.jar".to_string()],
            "неудаляемый битый файл должен попасть в failed, а не в repaired"
        );
        assert_eq!(report.repaired, 0);
        let installed = load_install_manifest("Cordelia").await.expect("манифест");
        assert_eq!(
            installed.files.get("libraries/installer.jar"),
            Some(&stale_hash),
            "хеш старого битого файла не должен попадать в манифест как свежий"
        );
        assert_eq!(
            std::fs::read(&target_path).expect("прежний файл на месте"),
            b"stale bytes"
        );
    }

    #[tokio::test]
    async fn broken_manifest_does_not_block_ensure_files() {
        let MockEnv { dir, mut server } = MockEnv::acquire("ensure_broken_manifest").await;
        dir.write_broken_install_manifest("Cordelia");
        let body = b"library bytes".to_vec();

        let report = mock_and_ensure(&mut server, "/libs/a.jar", &body, &dir, "libraries/a.jar")
            .await
            .expect("установка при битом манифесте");

        assert_eq!(report.repaired, 1);
        assert!(report.failed.is_empty());

        let installed = load_install_manifest("Cordelia").await.expect("манифест");
        assert!(
            installed.files.is_empty(),
            "файл с исходным хешем не должен записываться: {:?}",
            installed.files
        );
        let raw =
            std::fs::read_to_string(dir.root().join("manifest").join("installed_Cordelia.json"))
                .expect("чтение манифеста");
        assert!(serde_json::from_str::<InstallManifest>(&raw).is_ok());
    }

    #[tokio::test]
    async fn broken_manifest_does_not_block_record_installed_hash() {
        let dir = LauncherDirGuard::acquire("record_broken_manifest").await;
        dir.write_broken_install_manifest("Cordelia");

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("libraries")).expect("создание директории");
        let body = b"installer bytes".to_vec();
        std::fs::write(base.join("libraries").join("installer.jar"), &body).unwrap();

        record_installed_hash("Cordelia", &base, Path::new("libraries/installer.jar"))
            .await
            .expect("запись хеша при битом манифесте");

        let installed = load_install_manifest("Cordelia").await.expect("манифест");
        assert_eq!(
            installed.files.get("libraries/installer.jar"),
            Some(&sha1_hex(&body))
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn persist_failure_with_failed_files_keeps_report() {
        use std::os::unix::fs::PermissionsExt;

        let MockEnv { dir, mut server } = MockEnv::acquire("ensure_persist_fail").await;
        let body = b"good bytes".to_vec();
        server
            .mock("GET", "/libs/good.jar")
            .with_status(200)
            .with_body(body.clone())
            .create_async()
            .await;
        server
            .mock("GET", "/libs/bad.jar")
            .with_status(404)
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        let targets = vec![
            integrity_url_target(
                "libraries/good.jar",
                &sha1_hex(&body),
                format!("{}/libs/good.jar", server.url()),
            ),
            integrity_url_target(
                "libraries/bad.jar",
                ZERO_SHA1,
                format!("{}/libs/bad.jar", server.url()),
            ),
        ];

        std::fs::create_dir_all(dir.root().join("manifest")).expect("каталог манифеста");
        std::fs::set_permissions(
            dir.root().join("manifest"),
            std::fs::Permissions::from_mode(0o500),
        )
        .expect("каталог манифеста без права на запись");

        let report = ensure_files(
            &StepHandle::start("install", "Тест"),
            &base,
            "Cordelia",
            targets,
        )
        .await
        .expect("best-effort запись манифеста не должна ронять отчёт");

        std::fs::set_permissions(
            dir.root().join("manifest"),
            std::fs::Permissions::from_mode(0o755),
        )
        .expect("восстановление прав");

        assert_eq!(report.repaired, 1);
        assert_eq!(report.failed, vec!["libraries/bad.jar".to_string()]);
        assert_eq!(
            report.broken, 2,
            "числа отчёта должны оставаться согласованными при сбое записи манифеста"
        );
    }

    #[tokio::test]
    async fn parallel_writers_keep_all_hashes_and_manifest_valid() {
        let MockEnv { dir, mut server } = MockEnv::acquire("manifest_race").await;
        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("libraries")).expect("каталог libraries");
        std::fs::create_dir_all(base.join("mods")).expect("каталог mods");

        let mut records = Vec::new();
        for i in 0..6u32 {
            let rel = format!("libraries/lib{i}.jar");
            std::fs::write(base.join(&rel), format!("lib{i} bytes")).expect("файл библиотеки");
            let record_base = base.clone();
            records.push(tokio::spawn(async move {
                record_installed_hash("Cordelia", &record_base, Path::new(&rel)).await
            }));
        }

        let mut targets = Vec::new();
        for m in 0..2u32 {
            let body = format!("mod{m} bytes");
            server
                .mock("GET", format!("/mods/m{m}.jar").as_str())
                .with_status(200)
                .with_body(body.clone())
                .create_async()
                .await;
            targets.push(integrity_url_target(
                &format!("mods/m{m}.jar"),
                &sha1_hex(body.as_bytes()),
                format!("{}/mods/m{m}.jar", server.url()),
            ));
        }
        let ensure_base = base.clone();
        let ensure = tokio::spawn(async move {
            ensure_files(
                &StepHandle::start("install", "Тест"),
                &ensure_base,
                "Cordelia",
                targets,
            )
            .await
        });

        for record in records {
            record
                .await
                .expect("задача записи хеша")
                .expect("параллельная запись хеша");
        }
        let report = ensure
            .await
            .expect("задача установки")
            .expect("параллельная установка файлов");
        assert!(
            report.failed.is_empty(),
            "все загрузки должны были пройти: {:?}",
            report.failed
        );

        let installed = load_install_manifest("Cordelia")
            .await
            .expect("манифест после гонки");
        for i in 0..6u32 {
            assert_eq!(
                installed
                    .files
                    .get(&format!("libraries/lib{i}.jar"))
                    .map(String::as_str),
                Some(sha1_hex(format!("lib{i} bytes").as_bytes()).as_str()),
                "хеш lib{i} потерян в гонке записей"
            );
        }
        for m in 0..2u32 {
            assert!(
                !installed.files.contains_key(&format!("mods/m{m}.jar")),
                "файл m{m} с исходным хешем не должен попадать в манифест: {:?}",
                installed.files
            );
        }

        let raw =
            std::fs::read_to_string(dir.root().join("manifest").join("installed_Cordelia.json"))
                .expect("чтение манифеста с диска");
        assert!(
            serde_json::from_str::<InstallManifest>(&raw).is_ok(),
            "манифест не должен быть torn-файлом: {raw}"
        );
    }

    #[tokio::test]
    async fn ensure_files_emits_no_terminal_events() {
        use crate::utils::step_events::test_capture;

        let (_dir, _capture, base) =
            test_capture::seed_intact_project_file("ensure_no_terminal").await;

        let intact_report = ensure_files(
            &StepHandle::start("install", "Тест"),
            &base,
            "Cordelia",
            vec![integrity_url_target(
                "libraries/a.jar",
                &sha1_hex(b"content"),
                "http://127.0.0.1:1/a".to_string(),
            )],
        )
        .await
        .expect("отчёт по целым файлам");
        assert_eq!(intact_report.total, 1);
        assert!(intact_report.failed.is_empty());

        std::fs::remove_file(base.join("libraries/a.jar")).expect("удаление файла");
        std::fs::create_dir(base.join("libraries/a.jar")).expect("нечитаемый файл-каталог");

        let unreadable_report = ensure_files(
            &StepHandle::start("install", "Тест"),
            &base,
            "Cordelia",
            vec![integrity_url_target(
                "libraries/a.jar",
                ZERO_SHA1,
                "http://127.0.0.1:1/a".to_string(),
            )],
        )
        .await
        .expect("отчёт по нечитаемым файлам");
        assert_eq!(
            unreadable_report.failed,
            vec!["libraries/a.jar".to_string()]
        );

        assert!(
            test_capture::captured_terminals("install", None).is_empty(),
            "ensure_files не должен эмитить терминальные события — они за владельцем шага"
        );
    }

    #[tokio::test]
    async fn settle_install_step_fails_on_failed_and_finishes_as_skipped_when_intact() {
        use crate::utils::step_events::test_capture;
        use crate::utils::step_events::test_capture::{
            assert_single_terminal, TerminalExpectation,
        };

        let _capture = test_capture::CaptureGuard::new();

        let failed_report = IntegrityReport {
            failed: vec!["a.jar".to_string()],
            ..IntegrityReport::default()
        };
        let error = settle_install_step(StepHandle::start("settle.failed", "Тест"), &failed_report)
            .expect_err("неудачные скачивания должны фейлить шаг");
        assert!(
            error.to_string().contains("Не удалось скачать файлы"),
            "неожиданная ошибка: {error}"
        );

        let intact_report = IntegrityReport::default();
        settle_install_step(StepHandle::start("settle.skipped", "Тест"), &intact_report)
            .expect("целые файлы финишируют шаг");
        let repaired_report = IntegrityReport {
            broken: 2,
            ..IntegrityReport::default()
        };
        settle_install_step(StepHandle::start("settle.done", "Тест"), &repaired_report)
            .expect("отремонтированные файлы финишируют шаг");

        for (id, expected) in [
            ("settle.failed", TerminalExpectation::Failed),
            (
                "settle.skipped",
                TerminalExpectation::Finished { skipped: true },
            ),
            (
                "settle.done",
                TerminalExpectation::Finished { skipped: false },
            ),
        ] {
            assert_single_terminal(id, None, expected);
        }
    }
}

mod install_manifest_tests {
    use super::load_install_manifest_strict;
    use crate::test_support::LauncherDirGuard;
    use crate::utils::errors::LauncherError;

    #[tokio::test]
    async fn load_install_manifest_strict_wraps_read_failure_as_manifest_parse() {
        let dir = LauncherDirGuard::acquire("strict_manifest_read_fail").await;
        let manifest_path = dir.root().join("manifest").join("installed_Cordelia.json");
        std::fs::create_dir_all(&manifest_path).expect("каталог-заглушка на месте манифеста");

        let error = match load_install_manifest_strict("Cordelia").await {
            Ok(_) => panic!("каталог вместо файла должен давать ошибку"),
            Err(error) => error,
        };

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::ManifestParse(message))
                    if message.starts_with("Не удалось загрузить манифест установленных файлов:")
            ),
            "ожидался ManifestParse с прежним текстом: {error:#}"
        );
    }

    #[tokio::test]
    async fn load_install_manifest_strict_returns_default_when_manifest_missing() {
        let _dir = LauncherDirGuard::acquire("strict_manifest_missing").await;

        let manifest = load_install_manifest_strict("Cordelia")
            .await
            .expect("отсутствующий манифест даёт пустой");
        assert!(manifest.files.is_empty());
    }
}

mod check_integrity_tests {
    use super::*;
    use crate::test_support::{integrity_url_target, sha1_hex, write_test_file, LauncherDirGuard};
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
    use std::sync::Arc;

    async fn check_integrity_case<F, Fut>(
        label: &str,
        download_fn: F,
    ) -> (LauncherDirGuard, PathBuf, IntegrityReport)
    where
        F: Fn(String, PathBuf) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), anyhow::Error>> + Send + 'static,
    {
        let dir = LauncherDirGuard::acquire(label).await;
        let base = dir.project_dir("Cordelia");
        write_test_file(&base.join("a.txt"), b"corrupted");

        let report = check_integrity(
            &base,
            vec![integrity_url_target(
                "a.txt",
                &sha1_hex(b"good a"),
                "http://127.0.0.1:1/a".to_string(),
            )],
            "files.check",
            "Файлы сервера",
            download_fn,
        )
        .await
        .expect("отчёт проверки целостности");

        (dir, base, report)
    }

    #[tokio::test]
    async fn intact_files_skip_downloads() {
        let dir = LauncherDirGuard::acquire("integrity_intact").await;
        let base = dir.project_dir("Cordelia");
        write_test_file(&base.join("a.txt"), b"content a");
        write_test_file(&base.join("b.txt"), b"content b");

        let downloads = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&downloads);
        let report = check_integrity(
            &base,
            vec![
                integrity_url_target(
                    "a.txt",
                    &sha1_hex(b"content a"),
                    "http://127.0.0.1:1/a".to_string(),
                ),
                integrity_url_target(
                    "b.txt",
                    &sha1_hex(b"content b"),
                    "http://127.0.0.1:1/b".to_string(),
                ),
            ],
            "files.check",
            "Файлы сервера",
            move |_url, _dest| {
                counter.fetch_add(1, AtomicOrdering::Relaxed);
                async move { Ok(()) }
            },
        )
        .await
        .expect("проверка целостности");

        assert_eq!(report.total, 2);
        assert_eq!(report.broken, 0);
        assert_eq!(report.repaired, 0);
        assert_eq!(report.missing, 0);
        assert!(report.failed.is_empty());
        assert_eq!(
            downloads.load(AtomicOrdering::Relaxed),
            0,
            "целые файлы не должны перекачиваться"
        );
    }

    #[tokio::test]
    async fn broken_and_missing_files_are_restored() {
        let dir = LauncherDirGuard::acquire("integrity_repair").await;
        let base = dir.project_dir("Cordelia");
        write_test_file(&base.join("a.txt"), b"corrupted");
        write_test_file(&base.join("c.txt"), b"good c");

        let report = check_integrity(
            &base,
            vec![
                integrity_url_target(
                    "a.txt",
                    &sha1_hex(b"good a"),
                    "http://127.0.0.1:1/a".to_string(),
                ),
                integrity_url_target(
                    "b.txt",
                    &sha1_hex(b"good b"),
                    "http://127.0.0.1:1/b".to_string(),
                ),
                integrity_url_target(
                    "c.txt",
                    &sha1_hex(b"good c"),
                    "http://127.0.0.1:1/c".to_string(),
                ),
            ],
            "files.check",
            "Файлы сервера",
            move |url, dest| {
                let body: Vec<u8> = match url.as_str() {
                    "http://127.0.0.1:1/a" => b"good a".to_vec(),
                    "http://127.0.0.1:1/b" => b"good b".to_vec(),
                    other => panic!("неожиданный адрес загрузки: {other}"),
                };
                async move {
                    if let Some(parent) = dest.parent() {
                        tokio::fs::create_dir_all(parent).await.unwrap();
                    }
                    tokio::fs::write(&dest, body).await.unwrap();
                    Ok(())
                }
            },
        )
        .await
        .expect("проверка целостности");

        assert_eq!(report.total, 3);
        assert_eq!(report.broken, 2, "битый и отсутствующий файлы ломаются");
        assert_eq!(report.missing, 1);
        assert_eq!(report.repaired, 2);
        assert!(report.failed.is_empty());

        assert_eq!(
            tokio::fs::read(base.join("a.txt")).await.unwrap(),
            b"good a"
        );
        assert_eq!(
            tokio::fs::read(base.join("b.txt")).await.unwrap(),
            b"good b"
        );
    }

    #[tokio::test]
    async fn failed_downloads_are_reported_in_failed_list() {
        let (_dir, base, report) =
            check_integrity_case("integrity_failed", |_url, _dest| async move {
                Err(anyhow::anyhow!("сервер недоступен"))
            })
            .await;

        assert_eq!(report.broken, 1);
        assert_eq!(report.repaired, 0);
        assert_eq!(report.failed, vec!["a.txt".to_string()]);
        assert!(
            !base.join("a.txt").exists(),
            "битый файл удаляется до попытки восстановления"
        );
    }

    #[tokio::test]
    async fn restored_file_with_wrong_hash_is_reported_failed() {
        let (_dir, _base, report) =
            check_integrity_case("integrity_bad_restore", move |_url, dest| async move {
                tokio::fs::write(&dest, b"still wrong").await.unwrap();
                Ok(())
            })
            .await;

        assert_eq!(report.broken, 1);
        assert_eq!(report.repaired, 0);
        assert_eq!(report.failed, vec!["a.txt".to_string()]);
    }

    #[tokio::test]
    async fn unreadable_files_fail_step_when_nothing_to_repair() {
        use crate::utils::step_events::test_capture;
        use crate::utils::step_events::test_capture::{
            assert_single_terminal, TerminalExpectation,
        };

        let dir = LauncherDirGuard::acquire("integrity_unreadable_early").await;
        let _capture = test_capture::CaptureGuard::new();
        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("libraries/a.jar")).expect("нечитаемый файл-каталог");

        let report = check_integrity(
            &base,
            vec![integrity_url_target(
                "libraries/a.jar",
                &sha1_hex(b"good jar"),
                "http://127.0.0.1:1/a".to_string(),
            )],
            "files.check",
            "Файлы сервера",
            |_url, _dest| async move { Ok(()) },
        )
        .await
        .expect("отчёт проверки");

        assert_eq!(report.failed, vec!["libraries/a.jar".to_string()]);
        assert_eq!(report.broken, 0);

        assert_single_terminal("files.check", None, TerminalExpectation::Failed);
    }
}
