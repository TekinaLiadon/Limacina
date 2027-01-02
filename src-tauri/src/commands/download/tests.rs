use super::*;

mod project_config_write_tests {
    use super::{persist_java_install, store_java_install, store_loader_version};
    use crate::state::config::{current_project_config, load_config, set_project_config};
    use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
    use crate::test_support::LauncherDirGuard;
    use crate::utils::errors::LauncherError;
    use std::path::Path;
    use tokio::sync::Mutex;

    fn sample_config(
        name: &str,
        mc_version: &str,
        loader: ModLoader,
        loader_version: Option<&str>,
    ) -> ProjectConfig {
        ProjectConfig {
            project_name: name.to_string(),
            mc_version: mc_version.to_string(),
            mod_loader: loader,
            loader_version: loader_version.map(str::to_string),
            ..ProjectConfig::default()
        }
    }

    async fn seeded_with_target(
        label: &str,
        alpha: ProjectConfig,
        beta: ProjectConfig,
    ) -> (LauncherDirGuard, Mutex<GlobalState>, ProjectConfig) {
        let guard = LauncherDirGuard::acquire(label).await;
        alpha.save_config().await.expect("сохранение конфига Alpha");
        beta.save_config().await.expect("сохранение конфига Beta");
        let state = Mutex::new(GlobalState {
            project_config: alpha,
            ..GlobalState::default()
        });
        let target = current_project_config(&state).await.expect("проект Alpha");
        (guard, state, target)
    }

    async fn switched_projects(
        label: &str,
        alpha: ProjectConfig,
        beta: ProjectConfig,
        switch: ProjectConfig,
    ) -> (LauncherDirGuard, Mutex<GlobalState>, ProjectConfig) {
        let (guard, state, target) = seeded_with_target(label, alpha, beta).await;
        set_project_config(&state, switch)
            .await
            .expect("переключение активного проекта до конца записи");
        (guard, state, target)
    }

    #[tokio::test]
    async fn java_install_write_lands_in_target_project() {
        let (_guard, state, target) = seeded_with_target(
            "download_java_write_happy",
            sample_config("Alpha", "1.20.1", ModLoader::Vanilla, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
        )
        .await;

        let written = store_java_install(&state, &target, "/java/bin/java".to_string(), 17)
            .await
            .expect("запись установленной Java");

        assert!(written, "запись должна выполняться для активного проекта");
        let stored = current_project_config(&state)
            .await
            .expect("конфиг после записи");
        assert_eq!(stored.java_path.as_deref(), Some("/java/bin/java"));
        assert_eq!(stored.java_version, Some(17));
        let disk = load_config("Alpha").await.expect("конфиг Alpha с диска");
        assert_eq!(disk.java_path.as_deref(), Some("/java/bin/java"));
        assert_eq!(disk.java_version, Some(17));
    }

    #[tokio::test]
    async fn java_install_write_skips_when_active_project_switched() {
        let (_guard, state, target) = switched_projects(
            "download_java_write_switch",
            sample_config("Alpha", "1.20.1", ModLoader::Vanilla, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
        )
        .await;

        let written = store_java_install(&state, &target, "/java/bin/java".to_string(), 17)
            .await
            .expect("защищённая запись не должна давать ошибку");

        assert!(!written, "запись в чужой проект не должна выполняться");
        let active = current_project_config(&state)
            .await
            .expect("активный проект");
        assert_eq!(active.project_name, "Beta");
        assert_eq!(
            active.java_path, None,
            "конфиг Beta не должен получить чужую Java"
        );
        assert_eq!(active.java_version, None);
        let beta_disk = load_config("Beta").await.expect("конфиг Beta с диска");
        assert_eq!(
            beta_disk.java_path, None,
            "конфиг Beta на диске не должен измениться"
        );
        assert_eq!(beta_disk.java_version, None);
        let alpha_disk = load_config("Alpha").await.expect("конфиг Alpha с диска");
        assert_eq!(alpha_disk.java_path, None);
    }

    #[tokio::test]
    async fn persist_java_install_writes_path_and_parsed_major() {
        let (_guard, state, target) = seeded_with_target(
            "persist_java_install_happy",
            sample_config("Alpha", "1.20.1", ModLoader::Vanilla, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
        )
        .await;

        for (version, expected_major) in [("17.0.9", 17), ("21", 21), ("1.8.0_402", 1)] {
            persist_java_install(
                &state,
                &target,
                Path::new("/java/bin/java"),
                version,
                "Java",
            )
            .await
            .expect("запись установленной Java");

            let stored = current_project_config(&state)
                .await
                .expect("конфиг после записи");
            assert_eq!(stored.java_path.as_deref(), Some("/java/bin/java"));
            assert_eq!(stored.java_version, Some(expected_major));
        }
        let disk = load_config("Alpha").await.expect("конфиг Alpha с диска");
        assert_eq!(disk.java_path.as_deref(), Some("/java/bin/java"));
        assert_eq!(disk.java_version, Some(1));
    }

    #[tokio::test]
    async fn persist_java_install_skips_switched_project_and_logs_exact_text() {
        for (label, target_log, expected_log) in [
            (
                "persist_java_install_switch_java",
                "Java",
                "[java] Проект сменился во время установки Java, путь Java не записан (цель: Alpha)",
            ),
            (
                "persist_java_install_switch_alt",
                "альтернативной Java",
                "[java] Проект сменился во время установки альтернативной Java, путь Java не записан (цель: Alpha)",
            ),
        ] {
            let (_guard, state, target) = switched_projects(
                label,
                sample_config("Alpha", "1.20.1", ModLoader::Vanilla, None),
                sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
                sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
            )
            .await;

            persist_java_install(
                &state,
                &target,
                Path::new("/java/bin/java"),
                "17.0.9",
                target_log,
            )
            .await
            .expect("защищённая запись не должна давать ошибку");

            let active = current_project_config(&state)
                .await
                .expect("активный проект");
            assert_eq!(active.project_name, "Beta");
            assert_eq!(active.java_path, None);
            assert_eq!(active.java_version, None);
            let drained = crate::utils::logger_utils::drain_startup_logs();
            assert!(
                drained.iter().any(|payload| payload.line == expected_log),
                "лог должен сохранять текст про смену проекта: {:?}",
                drained
                    .iter()
                    .map(|payload| &payload.line)
                    .collect::<Vec<_>>()
            );
        }
    }

    #[tokio::test]
    async fn persist_java_install_rejects_unparsable_version() {
        let (_guard, state, target) = seeded_with_target(
            "persist_java_install_bad_version",
            sample_config("Alpha", "1.20.1", ModLoader::Vanilla, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
        )
        .await;

        for version in ["", "not-a-version"] {
            let error = persist_java_install(
                &state,
                &target,
                Path::new("/java/bin/java"),
                version,
                "Java",
            )
            .await
            .expect_err("нечисловая версия Java должна отклоняться");
            assert!(
                matches!(
                    error.downcast_ref::<LauncherError>(),
                    Some(LauncherError::Java(_))
                ),
                "ожидается ошибка Java: {error:#}"
            );
            assert!(
                error
                    .to_string()
                    .contains("Не удалось определить мажорную версию Java"),
                "ошибка должна называть причину: {error}"
            );
        }

        let stored = current_project_config(&state)
            .await
            .expect("конфиг после ошибки");
        assert_eq!(stored.java_path, None);
        assert_eq!(stored.java_version, None);
    }

    #[tokio::test]
    async fn loader_version_write_lands_in_target_project() {
        let (_guard, state, target) = seeded_with_target(
            "download_loader_write_happy",
            sample_config("Alpha", "1.20.1", ModLoader::Fabric, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
        )
        .await;

        let written = store_loader_version(&state, &target, "0.16.9".to_string())
            .await
            .expect("запись версии лоадера");

        assert!(written, "запись должна выполняться для активного проекта");
        let stored = current_project_config(&state)
            .await
            .expect("конфиг после записи");
        assert_eq!(stored.loader_version.as_deref(), Some("0.16.9"));
        let disk = load_config("Alpha").await.expect("конфиг Alpha с диска");
        assert_eq!(disk.loader_version.as_deref(), Some("0.16.9"));
    }

    #[tokio::test]
    async fn loader_version_write_skips_when_active_project_switched() {
        let (_guard, state, target) = switched_projects(
            "download_loader_write_switch",
            sample_config("Alpha", "1.20.1", ModLoader::Fabric, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
        )
        .await;

        let written = store_loader_version(&state, &target, "0.16.9".to_string())
            .await
            .expect("защищённая запись не должна давать ошибку");

        assert!(!written, "loader_version не должен попасть в чужой проект");
        let active = current_project_config(&state)
            .await
            .expect("активный проект");
        assert_eq!(active.project_name, "Beta");
        assert_eq!(active.loader_version, None);
        let beta_disk = load_config("Beta").await.expect("конфиг Beta с диска");
        assert_eq!(beta_disk.loader_version, None);
        let alpha_disk = load_config("Alpha").await.expect("конфиг Alpha с диска");
        assert_eq!(alpha_disk.loader_version, None);
    }

    #[tokio::test]
    async fn loader_version_write_keeps_explicit_choice() {
        let (_guard, state, target) = seeded_with_target(
            "download_loader_write_kept",
            sample_config("Alpha", "1.20.1", ModLoader::Fabric, Some("0.14.21")),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
        )
        .await;

        let written = store_loader_version(&state, &target, "0.16.9".to_string())
            .await
            .expect("защищённая запись не должна давать ошибку");

        assert!(
            !written,
            "выбранная пользователем версия лоадера не перезаписывается"
        );
        let stored = current_project_config(&state)
            .await
            .expect("конфиг после записи");
        assert_eq!(stored.loader_version.as_deref(), Some("0.14.21"));
    }

    #[tokio::test]
    async fn loader_version_write_skips_when_mc_version_changed() {
        let (_guard, state, target) = switched_projects(
            "download_loader_write_mc_changed",
            sample_config("Alpha", "1.20.1", ModLoader::Fabric, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
            sample_config("Alpha", "1.21.4", ModLoader::Fabric, None),
        )
        .await;

        let written = store_loader_version(&state, &target, "0.16.9".to_string())
            .await
            .expect("защищённая запись не должна давать ошибку");

        assert!(
            !written,
            "loader_version не записывается при несовпадении mc_version"
        );
        let stored = current_project_config(&state)
            .await
            .expect("конфиг после записи");
        assert_eq!(stored.loader_version, None);
    }

    #[tokio::test]
    async fn loader_version_write_skips_when_loader_changed() {
        let (_guard, state, target) = switched_projects(
            "download_loader_write_loader_changed",
            sample_config("Alpha", "1.20.1", ModLoader::Fabric, None),
            sample_config("Beta", "1.21.4", ModLoader::Vanilla, None),
            sample_config("Alpha", "1.20.1", ModLoader::Forge, None),
        )
        .await;

        let written = store_loader_version(&state, &target, "0.16.9".to_string())
            .await
            .expect("защищённая запись не должна давать ошибку");

        assert!(
            !written,
            "loader_version не записывается при несовпадении лоадера"
        );
        let stored = current_project_config(&state)
            .await
            .expect("конфиг после записи");
        assert_eq!(stored.loader_version, None);
    }
}

mod open_mods_folder_tests {
    use super::ensure_mods_dir;
    use crate::test_support::LauncherDirGuard;

    #[tokio::test]
    async fn creates_missing_mods_dir() {
        let _guard = LauncherDirGuard::acquire("mods_dir_create").await;

        let mods_dir = ensure_mods_dir("Proj")
            .await
            .expect("папка модов должна создаваться");

        assert!(mods_dir.ends_with("mods"), "путь: {mods_dir:?}");
        assert!(mods_dir.is_dir(), "папка должна существовать на диске");
    }

    #[tokio::test]
    async fn keeps_existing_mods_dir() {
        let guard = LauncherDirGuard::acquire("mods_dir_exists").await;
        std::fs::create_dir_all(guard.project_dir("Proj").join("mods"))
            .expect("создание существующей папки");

        ensure_mods_dir("Proj")
            .await
            .expect("существующая папка не должна давать ошибку");
    }

    #[tokio::test]
    async fn errors_when_mods_path_is_a_file() {
        let guard = LauncherDirGuard::acquire("mods_dir_file").await;
        let project_dir = guard.project_dir("Proj");
        std::fs::create_dir_all(&project_dir).expect("создание папки проекта");
        std::fs::write(project_dir.join("mods"), b"not a dir").expect("запись файла");

        let error = ensure_mods_dir("Proj")
            .await
            .expect_err("файл вместо папки должен давать ошибку");

        assert!(
            error.to_string().contains("Не удалось создать папку модов"),
            "ошибка должна быть понятной: {error}"
        );
    }
}

mod fetch_optional_mods_tests {
    use super::fetch_optional_mods_inner;
    use crate::state::config::load_config;
    use crate::state::dto::{ModLoader, ProjectConfig};
    use crate::test_support::{
        offline_global_state, online_global_state, sha1_hex, LauncherDirGuard, MockEnv,
    };
    use serde_json::json;

    #[tokio::test]
    async fn fetch_optional_mods_sorts_by_filename_and_drops_unsafe_paths() {
        let MockEnv { dir: _, mut server } = MockEnv::acquire("optional_mods_list_sorted").await;
        let hash = sha1_hex(b"optional jar");
        server
            .mock("GET", "/v1/launcher/files/optional-mods")
            .with_status(200)
            .with_body(
                json!({
                    "optional-mods/b.jar": hash,
                    "optional-mods/a.jar": hash,
                    "../evil.jar": hash
                })
                .to_string(),
            )
            .create_async()
            .await;

        let state = online_global_state("Cordelia", "tester", &server.url(), true);
        let entries = fetch_optional_mods_inner(&state)
            .await
            .expect("список необязательных модов");

        assert_eq!(
            entries.len(),
            2,
            "ключ с .. должен отбрасываться с логом: {entries:?}"
        );
        assert_eq!(entries[0].path, "optional-mods/a.jar");
        assert_eq!(entries[1].path, "optional-mods/b.jar");
        assert_eq!(
            entries[0].hash, hash,
            "hash должен приходить из карты сервера"
        );
    }

    #[tokio::test]
    async fn fetch_optional_mods_returns_err_on_server_500() {
        let MockEnv { dir: _, mut server } = MockEnv::acquire("optional_mods_list_500").await;
        server
            .mock("GET", "/v1/launcher/files/optional-mods")
            .with_status(500)
            .with_body("boom")
            .create_async()
            .await;

        let state = online_global_state("Cordelia", "tester", &server.url(), true);
        let error = fetch_optional_mods_inner(&state)
            .await
            .expect_err("500 от сервера должен быть ошибкой");

        assert!(
            error.to_string().contains("500"),
            "ошибка должна называть статус сервера: {error}"
        );
    }

    #[tokio::test]
    async fn fetch_optional_mods_offline_profile_skips_http() {
        let MockEnv { dir: _, mut server } = MockEnv::acquire("optional_mods_list_offline").await;
        let unused_mock = server
            .mock("GET", "/v1/launcher/files/optional-mods")
            .with_status(200)
            .with_body("{}")
            .expect(0)
            .create_async()
            .await;

        let state = offline_global_state("Cordelia");
        let entries = fetch_optional_mods_inner(&state)
            .await
            .expect("офлайн-профиль должен возвращать пустой список");

        assert!(
            entries.is_empty(),
            "офлайн-профиль не должен иметь необязательных модов: {entries:?}"
        );
        unused_mock.assert_async().await;
    }

    #[tokio::test]
    async fn optional_mods_absent_in_toml_reads_as_empty() {
        let guard = LauncherDirGuard::acquire("optional_mods_toml_absent").await;
        let config = ProjectConfig {
            project_name: "Alpha".to_string(),
            mc_version: "1.20.1".to_string(),
            mod_loader: ModLoader::Fabric,
            optional_mods: vec!["optional-mods/a.jar".to_string()],
            ..ProjectConfig::default()
        };
        config.save_config().await.expect("сохранение конфига");

        let path = guard.root().join("project/config/Alpha.toml");
        let raw = std::fs::read_to_string(&path).expect("чтение конфига");
        let stripped: String = raw
            .lines()
            .filter(|line| !line.trim_start().starts_with("optionalMods"))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, stripped).expect("перезапись конфига без поля");

        let loaded = load_config("Alpha").await.expect("чтение конфига без поля");
        assert!(
            loaded.optional_mods.is_empty(),
            "toml без поля optionalMods должен читаться как пустой выбор: {:?}",
            loaded.optional_mods
        );
    }

    #[tokio::test]
    async fn optional_mods_survives_toml_roundtrip() {
        let guard = LauncherDirGuard::acquire("optional_mods_toml_roundtrip").await;
        let config = ProjectConfig {
            project_name: "Alpha".to_string(),
            mc_version: "1.20.1".to_string(),
            mod_loader: ModLoader::Fabric,
            optional_mods: vec![
                "optional-mods/a.jar".to_string(),
                "optional-mods/b.jar".to_string(),
            ],
            ..ProjectConfig::default()
        };
        config.save_config().await.expect("сохранение конфига");

        let path = guard.root().join("project/config/Alpha.toml");
        let raw = std::fs::read_to_string(&path).expect("чтение конфига");
        assert!(
            raw.contains("optionalMods"),
            "поле должно сериализоваться в camelCase: {raw}"
        );

        let loaded = load_config("Alpha").await.expect("чтение конфига обратно");
        assert_eq!(
            loaded.optional_mods,
            vec![
                "optional-mods/a.jar".to_string(),
                "optional-mods/b.jar".to_string()
            ],
            "записанный optional_mods должен читаться обратно"
        );
    }

    #[tokio::test]
    async fn fetch_optional_mods_bounds_oversized_error_body() {
        let MockEnv { dir: _, mut server } =
            MockEnv::acquire("optional_mods_list_oversized_500").await;
        let padding = "y".repeat(128 * 1024);
        server
            .mock("GET", "/v1/launcher/files/optional-mods")
            .with_status(500)
            .with_body(format!("сервер упал {padding}"))
            .create_async()
            .await;

        let state = online_global_state("Cordelia", "tester", &server.url(), true);
        let error = fetch_optional_mods_inner(&state)
            .await
            .expect_err("500 от сервера должен быть ошибкой");

        let rendered = error.to_string();
        assert!(
            rendered.contains("500"),
            "ошибка должна называть статус сервера: {rendered}"
        );
        assert!(
            !rendered.contains(&padding),
            "тело сверх лимита не должно попадать в ошибку целиком: {}",
            rendered.chars().count()
        );
        assert!(
            rendered.chars().count() <= 500,
            "ошибка должна нести не больше 256 символов тела: {}",
            rendered.chars().count()
        );

        let drained = crate::utils::logger_utils::drain_startup_logs();
        let log_line = drained
            .iter()
            .find(|payload| {
                payload.is_error
                    && payload.line.contains("[optional-mods] Сервер вернул 500")
                    && !payload.line.contains("boom")
            })
            .map(|payload| payload.line.clone());
        let Some(log_line) = log_line else {
            panic!("лог ошибки должен попадать в буфер консоли");
        };
        assert!(
            !log_line.contains(&padding),
            "тело сверх лимита не должно попадать в лог целиком"
        );
        assert!(
            log_line.chars().count() <= 600,
            "лог должен нести не больше 256 символов тела: {}",
            log_line.chars().count()
        );
    }
}
