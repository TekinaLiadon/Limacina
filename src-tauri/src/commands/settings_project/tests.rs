use super::*;

mod available_cores_tests {
    use super::available_cpu_cores;

    #[tokio::test]
    async fn returns_positive_core_count() {
        let cores = available_cpu_cores().await.expect("число ядер хоста");
        assert!(cores >= 1, "число ядер должно быть положительным: {cores}");
    }
}

mod load_settings_tests {
    use super::load_settings_project_inner;
    use crate::state::config::{load_config, seed_broken_project_config};
    use crate::state::dto::{GlobalState, ProjectConfig};
    use crate::test_support::{offline_project_config, LauncherDirGuard};
    use tokio::sync::Mutex;

    fn offline_config(name: &str) -> ProjectConfig {
        ProjectConfig {
            max_memory: "-Xmx8G".to_string(),
            ..offline_project_config(name)
        }
    }

    #[tokio::test]
    async fn load_settings_recovers_offline_profile_without_server() {
        let guard = LauncherDirGuard::acquire("load_settings_missing_offline").await;
        let state = Mutex::new(GlobalState {
            project_config: offline_config("Solo"),
            ..GlobalState::default()
        });

        let config = load_settings_project_inner(&state, "Solo")
            .await
            .expect("потерянный конфиг офлайн-профиля восстанавливается из памяти");

        assert!(
            !config.online,
            "офлайн-профиль не должен становиться онлайн"
        );
        assert_eq!(config.mc_version, "1.20.1");
        assert_eq!(
            config.server_url.as_deref(),
            Some("https://per-project.example.com"),
            "сервер проекта не должен теряться при восстановлении"
        );

        let restored = load_config("Solo")
            .await
            .expect("восстановленный конфиг персистится");
        assert!(
            !restored.online,
            "на диске должен оказаться офлайн-конфиг: {}",
            guard.root().display()
        );
    }

    #[tokio::test]
    async fn load_settings_recovers_corrupt_profile_with_backup() {
        let (_guard, config_dir) = seed_broken_project_config("Solo").await;
        let state = Mutex::new(GlobalState {
            project_config: offline_config("Solo"),
            ..GlobalState::default()
        });

        let config = load_settings_project_inner(&state, "Solo")
            .await
            .expect("битый конфиг офлайн-профиля восстанавливается без сервера");

        assert!(
            !config.online,
            "офлайн-профиль не должен становиться онлайн"
        );
        assert_eq!(config.mc_version, "1.20.1");
        assert!(
            config_dir.join("Solo.toml.bak").exists(),
            "битый файл сохраняется в бэкап"
        );
        assert_eq!(
            config.server_url.as_deref(),
            Some("https://per-project.example.com"),
            "адрес проекта сохраняется при восстановлении из памяти"
        );
        let restored = load_config("Solo")
            .await
            .expect("конфиг перезаписан рабочим");
        assert!(!restored.online);
        assert_eq!(
            restored.server_url.as_deref(),
            Some("https://per-project.example.com"),
            "на диске должен остаться адрес проекта"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn load_settings_propagates_transient_read_errors_without_overwrite() {
        use std::os::unix::fs::PermissionsExt;

        let guard = LauncherDirGuard::acquire("load_settings_transient").await;
        let config_dir = guard.root().join("project").join("config");
        std::fs::create_dir_all(&config_dir).expect("создание config");
        let toml_path = config_dir.join("Solo.toml");
        std::fs::write(&toml_path, "mcVersion = \"1.20.1\"\n").expect("запись toml");
        std::fs::set_permissions(&toml_path, std::fs::Permissions::from_mode(0o000))
            .expect("запрет чтения конфига");
        let state = Mutex::new(GlobalState {
            project_config: offline_config("Solo"),
            ..GlobalState::default()
        });

        let result = load_settings_project_inner(&state, "Solo").await;
        std::fs::set_permissions(&toml_path, std::fs::Permissions::from_mode(0o644))
            .expect("возврат прав");

        let error = result.expect_err("ошибка чтения должна доходить до вызывающего");
        assert!(
            error.to_string().contains("Не удалось прочитать конфиг"),
            "ошибка должна называть операцию: {error:#}"
        );
        assert_eq!(
            std::fs::read_to_string(&toml_path).expect("чтение после возврата прав"),
            "mcVersion = \"1.20.1\"\n",
            "транзиентная ошибка не должна перезаписывать конфиг: {}",
            guard.root().display()
        );
    }
}

mod probe_java_tests {
    use super::probe_java_version;
    use crate::utils::path_access::approve_selected_directory;

    #[tokio::test]
    async fn empty_path_is_rejected() {
        let error = probe_java_version("   ".to_string())
            .await
            .expect_err("пустой путь должен отклоняться");

        assert!(
            error.message.contains("Не указана папка"),
            "ошибка должна объяснять причину: {error:?}"
        );
    }

    #[tokio::test]
    async fn relative_path_is_rejected_before_disk_access() {
        let error = probe_java_version("java/jdk-21".to_string())
            .await
            .expect_err("относительный путь должен отклоняться");

        assert!(
            error.message.contains("должен быть абсолютным"),
            "ошибка должна объяснять причину: {error:?}"
        );
    }

    #[tokio::test]
    async fn missing_folder_is_rejected() {
        let missing = std::env::temp_dir().join("limacina_probe_java_missing");
        let error = probe_java_version(missing.to_string_lossy().into_owned())
            .await
            .expect_err("несуществующая папка должна отклоняться");

        assert!(
            error.message.contains("не существует или недоступна"),
            "ошибка должна объяснять причину: {error:?}"
        );
    }

    #[tokio::test]
    async fn file_instead_of_folder_is_rejected() {
        let dir = crate::test_support::TempDir::new("probe_java_file");
        let file = dir.0.join("java.txt");
        std::fs::write(&file, b"not a dir").expect("файл-заглушка");

        let error = probe_java_version(file.to_string_lossy().into_owned())
            .await
            .expect_err("файл вместо папки должен отклоняться");

        assert!(
            error.message.contains("не существует или недоступна"),
            "ошибка должна объяснять причину: {error:?}"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_returns_the_executable_found_in_the_folder() {
        use std::os::unix::fs::PermissionsExt;

        let dir = crate::test_support::TempDir::new("probe_java_ok");
        let bin = dir.0.join("bin");
        std::fs::create_dir_all(&bin).expect("папка bin");
        let java = bin.join("java");
        std::fs::write(
            &java,
            b"#!/bin/sh\necho 'openjdk version \"21.0.3\" 2024-04-16'\n",
        )
        .expect("скрипт java");
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755))
            .expect("права на запуск");
        approve_selected_directory(&dir.0).expect("папка выбрана через диалог");

        let probe = probe_java_version(dir.0.to_string_lossy().into_owned())
            .await
            .expect("проба должна вернуть исполняемый файл и версию");

        assert_eq!(
            probe.java_path,
            java.to_string_lossy(),
            "в поле должен попадать найденный bin/java, а не выбранная папка"
        );
        assert_eq!(probe.java_version, 21, "версия берётся из java -version");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unapproved_folder_is_rejected_without_running_java() {
        use std::os::unix::fs::PermissionsExt;

        let dir = crate::test_support::TempDir::new("probe_java_unapproved");
        let bin = dir.0.join("bin");
        std::fs::create_dir_all(&bin).expect("папка bin");
        let marker = dir.0.join("executed");
        let java = bin.join("java");
        std::fs::write(
            &java,
            format!(
                "#!/bin/sh\ntouch '{}'\necho 'openjdk version \"21.0.3\" 2024-04-16'\n",
                marker.display()
            ),
        )
        .expect("скрипт java");
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755))
            .expect("права на запуск");

        let error = probe_java_version(dir.0.to_string_lossy().into_owned())
            .await
            .expect_err("папка без выбора через диалог должна отклоняться");

        assert_eq!(
            error.code, "invalid_input",
            "ожидается InvalidInput: {error:?}"
        );
        assert!(
            !marker.exists(),
            "для отклонённого пути Command::new не должен запускаться"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn symlink_folder_escaping_approved_root_is_rejected() {
        use std::os::unix::fs::PermissionsExt;

        let dir = crate::test_support::TempDir::new("probe_java_symlink");
        let allowed = dir.0.join("allowed");
        let outside = dir.0.join("outside");
        std::fs::create_dir_all(&allowed).expect("папка allowed");
        std::fs::create_dir_all(outside.join("bin")).expect("папка outside/bin");
        let marker = dir.0.join("executed");
        let java = outside.join("bin").join("java");
        std::fs::write(
            &java,
            format!(
                "#!/bin/sh\ntouch '{}'\necho 'openjdk version \"21.0.3\" 2024-04-16'\n",
                marker.display()
            ),
        )
        .expect("скрипт java");
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755))
            .expect("права на запуск");
        let link = allowed.join("java-link");
        std::os::unix::fs::symlink(&outside, &link).expect("симлинк наружу");
        approve_selected_directory(&allowed).expect("одобрение разрешённой папки");

        let error = probe_java_version(link.to_string_lossy().into_owned())
            .await
            .expect_err("симлинк наружу должен отклоняться");

        assert_eq!(
            error.code, "invalid_input",
            "ожидается InvalidInput для симлинка наружу: {error:?}"
        );
        assert!(
            !marker.exists(),
            "для отклонённого симлинка Command::new не должен запускаться"
        );
    }
}

mod save_settings_tests {
    use super::{
        clear_minecraft_config_inner, load_settings_project_inner, move_staging_to_old_config,
        save_project_settings,
    };
    use crate::state::config::{load_config, slow_java_path_update};
    use crate::state::dto::{GlobalState, ProjectConfig};
    use crate::test_support::{seeded_global_state, LauncherDirGuard};
    use crate::utils::errors::LauncherError;
    use crate::utils::java::extract_java_major;
    use tokio::sync::Mutex;

    #[tokio::test]
    async fn clear_finalizes_interrupted_old_config_rename() {
        let dir = LauncherDirGuard::acquire("clear_minecraft_staging").await;
        let game_dir = dir.project_dir("Cordelia");
        let staging = game_dir.join("old_config.part");
        std::fs::create_dir_all(staging.join("options.txt").parent().unwrap()).unwrap();
        std::fs::write(staging.join("options.txt"), b"mouse_sensitive=1").unwrap();

        let message = clear_minecraft_config_inner("Cordelia", true)
            .await
            .expect("прерванный перенос должен финализироваться");

        assert!(
            message.contains("резервную копию"),
            "ожидается сообщение о переносе: {message}"
        );
        assert!(
            game_dir.join("old_config").join("options.txt").exists(),
            "конфиги должны оказаться в old_config"
        );
        assert!(!staging.exists(), "staging-папка должна исчезнуть");
    }

    #[tokio::test]
    async fn move_staging_to_old_config_replaces_previous_backup() {
        let dir = LauncherDirGuard::acquire("move_staging_replaces").await;
        let game_dir = dir.project_dir("Cordelia");
        let old = game_dir.join("old_config");
        let staging = game_dir.join("old_config.part");
        std::fs::create_dir_all(&old).expect("старый old_config");
        std::fs::write(old.join("stale.txt"), b"old").expect("файл старой копии");
        std::fs::create_dir_all(&staging).expect("staging");
        std::fs::write(staging.join("fresh.txt"), b"new").expect("файл новой копии");

        move_staging_to_old_config(&game_dir)
            .await
            .expect("перенос staging в old_config");

        assert!(
            old.join("fresh.txt").exists(),
            "новая копия должна стать old_config"
        );
        assert!(
            !old.join("stale.txt").exists(),
            "старая копия должна быть удалена"
        );
        assert!(!staging.exists(), "staging-папка должна исчезнуть");
    }

    #[tokio::test]
    async fn move_staging_to_old_config_creates_backup_when_none_exists() {
        let dir = LauncherDirGuard::acquire("move_staging_creates").await;
        let game_dir = dir.project_dir("Cordelia");
        let staging = game_dir.join("old_config.part");
        std::fs::create_dir_all(&staging).expect("staging");
        std::fs::write(staging.join("options.txt"), b"fov:90").expect("файл staging");

        move_staging_to_old_config(&game_dir)
            .await
            .expect("перенос без существующего old_config");

        assert!(game_dir.join("old_config").join("options.txt").exists());
        assert!(!staging.exists());
    }

    #[tokio::test]
    async fn move_staging_to_old_config_fails_when_staging_missing() {
        let dir = LauncherDirGuard::acquire("move_staging_missing").await;
        let game_dir = dir.project_dir("Cordelia");

        let error = move_staging_to_old_config(&game_dir)
            .await
            .expect_err("отсутствующий staging должен давать ошибку");

        let message = format!("{error:#}");
        assert!(
            message.contains("Не удалось переименовать папку"),
            "текст ошибки переноса должен сохраняться: {message}"
        );
        assert!(!game_dir.join("old_config").exists());
    }

    #[tokio::test]
    async fn clear_without_keep_removes_interrupted_staging() {
        let dir = LauncherDirGuard::acquire("clear_minecraft_staging_delete").await;
        let game_dir = dir.project_dir("Cordelia");
        let staging = game_dir.join("old_config.part");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("options.txt"), b"x").unwrap();

        let message = clear_minecraft_config_inner("Cordelia", false)
            .await
            .expect("удаление без резервной копии");

        assert!(
            message.contains("удалены") || message.contains("удалена"),
            "ожидается сообщение об удалении: {message}"
        );
        assert!(
            !staging.exists(),
            "staging должен быть удалён без финализации"
        );
        assert!(
            !game_dir.join("old_config").exists(),
            "old_config не должен создаваться без keep_old_configs"
        );
    }

    #[tokio::test]
    async fn parallel_clears_are_serialized_and_both_succeed() {
        let dir = LauncherDirGuard::acquire("clear_minecraft_parallel").await;
        let game_dir = dir.project_dir("Cordelia");
        let config = game_dir.join("config");
        std::fs::create_dir_all(&config).expect("создание config");
        std::fs::write(config.join("options.txt"), b"fov:90").expect("создание options.txt");

        let (first, second) = tokio::join!(
            clear_minecraft_config_inner("Cordelia", true),
            clear_minecraft_config_inner("Cordelia", true),
        );

        let first = first.expect("первая очистка должна пройти");
        let second = second.expect("параллельная очистка должна ждать лок, а не падать");
        assert!(
            first.contains("резервную копию") || second.contains("резервную копию"),
            "ровно одна из очисток должна переносить конфиги: {first} / {second}"
        );
        assert!(
            game_dir.join("old_config").join("options.txt").exists(),
            "конфиги должны оказаться в old_config"
        );
        assert!(
            !game_dir.join("old_config.part").exists(),
            "staging не должен оставаться после параллельных очисток"
        );
        assert!(!config.exists(), "исходная папка config должна исчезнуть");
    }

    #[tokio::test]
    async fn settings_save_survives_parallel_config_update() {
        let (_guard, state) = seeded_global_state(
            "project_config_settings_race",
            ProjectConfig {
                project_name: "RaceSave".to_string(),
                mc_version: "1.20.1".to_string(),
                ..ProjectConfig::default()
            },
        )
        .await;

        let payload = ProjectConfig {
            project_name: "RaceSave".to_string(),
            mc_version: "1.20.1".to_string(),
            max_memory: "-Xmx8G".to_string(),
            ..ProjectConfig::default()
        };

        let (update_result, save_result) = tokio::join!(
            slow_java_path_update(&state),
            save_project_settings(&state, payload),
        );
        update_result.expect("мутация java_path");
        let saved = save_result.expect("сохранение настроек");
        assert_eq!(
            saved.max_memory, "-Xmx8G",
            "параллельное сохранение настроек не должно теряться"
        );
    }

    #[tokio::test]
    async fn project_switch_survives_parallel_settings_save() {
        let _guard = LauncherDirGuard::acquire("project_switch_race").await;
        for name in ["SwitchFrom", "SwitchTo"] {
            ProjectConfig {
                project_name: name.to_string(),
                mc_version: "1.20.1".to_string(),
                ..ProjectConfig::default()
            }
            .save_config()
            .await
            .expect("сохранение конфига проекта");
        }
        let state = Mutex::new(GlobalState {
            project_config: ProjectConfig {
                project_name: "SwitchFrom".to_string(),
                mc_version: "1.20.1".to_string(),
                ..ProjectConfig::default()
            },
            ..Default::default()
        });

        let (save_result, switch_result) = tokio::join!(
            slow_java_path_update(&state),
            load_settings_project_inner(&state, "SwitchTo"),
        );
        save_result.expect("сохранение настроек");
        switch_result.expect("переключение проекта");

        let saved = load_config("SwitchFrom").await.expect("чтение конфига");
        assert_eq!(
            saved.java_path.as_deref(),
            Some("java-path"),
            "параллельное сохранение настроек не должно теряться при переключении проекта"
        );

        let current = state.lock().await.project_config.clone();
        assert_eq!(
            current.project_name, "SwitchTo",
            "переключение проекта не должно откатываться параллельным сохранением"
        );
    }

    #[test]
    fn extracts_major_from_java_version_output() {
        assert_eq!(
            extract_java_major(r#"openjdk version "21.0.3" 2024-04-16"#),
            Some(21)
        );
        assert_eq!(extract_java_major(r#"java version "1.8.0_392""#), Some(8));
        assert_eq!(extract_java_major("no version here"), None);
    }

    #[tokio::test]
    async fn settings_save_rejects_zero_cpu_cores() {
        let (_guard, state, payload) = cores_settings("settings_cpu_cores_zero", Some(0)).await;
        let error = save_project_settings(&state, payload)
            .await
            .expect_err("нулевое число ядер должно отклоняться");

        assert!(
            error.to_string().contains("ядер CPU"),
            "ошибка должна называть настройку: {error}"
        );
    }

    async fn cores_settings(
        label: &str,
        cpu_cores: Option<u16>,
    ) -> (LauncherDirGuard, Mutex<GlobalState>, ProjectConfig) {
        let (guard, state) = seeded_global_state(
            label,
            ProjectConfig {
                project_name: "Cores".to_string(),
                mc_version: "1.20.1".to_string(),
                ..ProjectConfig::default()
            },
        )
        .await;
        let payload = ProjectConfig {
            project_name: "Cores".to_string(),
            mc_version: "1.20.1".to_string(),
            cpu_cores,
            ..ProjectConfig::default()
        };
        (guard, state, payload)
    }

    #[tokio::test]
    async fn settings_save_rejects_cpu_cores_above_available() {
        let available = crate::utils::env_info::available_cpu_cores().expect("число ядер хоста");
        let (_guard, state, payload) =
            cores_settings("settings_cpu_cores_high", Some(available.saturating_add(1))).await;
        let error = save_project_settings(&state, payload)
            .await
            .expect_err("значение больше доступных ядер должно отклоняться");

        assert!(
            error.to_string().contains("Допустимо"),
            "ошибка должна называть допустимый диапазон: {error}"
        );
    }

    #[tokio::test]
    async fn settings_save_keeps_valid_cpu_cores() {
        let available = crate::utils::env_info::available_cpu_cores().expect("число ядер хоста");
        let (_guard, state, payload) =
            cores_settings("settings_cpu_cores_valid", Some(available)).await;
        let saved = save_project_settings(&state, payload)
            .await
            .expect("валидное число ядер сохраняется");

        assert_eq!(saved.cpu_cores, Some(available));
    }

    fn java_version_project() -> ProjectConfig {
        ProjectConfig {
            project_name: "JavaVer".to_string(),
            mc_version: "1.20.1".to_string(),
            java_path: Some("/old/java".to_string()),
            java_version: Some(17),
            ..ProjectConfig::default()
        }
    }

    #[tokio::test]
    async fn settings_save_keeps_java_version_only_while_path_unchanged() {
        let (_guard, state) =
            seeded_global_state("settings_java_version", java_version_project()).await;

        let same_path = ProjectConfig {
            project_name: "JavaVer".to_string(),
            mc_version: "1.20.1".to_string(),
            java_path: Some("/old/java".to_string()),
            java_version: Some(99),
            ..ProjectConfig::default()
        };
        let saved = save_project_settings(&state, same_path)
            .await
            .expect("сохранение с тем же java_path");
        assert_eq!(
            saved.java_version,
            Some(17),
            "неизменный java_path сохраняет известную версию из stored-конфига, а не значение формы"
        );

        let new_path = ProjectConfig {
            project_name: "JavaVer".to_string(),
            mc_version: "1.20.1".to_string(),
            java_path: Some("/new/java".to_string()),
            ..ProjectConfig::default()
        };
        let saved = save_project_settings(&state, new_path)
            .await
            .expect("сохранение с новым java_path без версии");
        assert_eq!(
            saved.java_version, None,
            "смена java_path без пробы сбрасывает версию до безопасного значения"
        );
    }

    #[tokio::test]
    async fn settings_save_uses_probed_java_version_when_path_changes() {
        let (_guard, state) =
            seeded_global_state("settings_java_version_probed", java_version_project()).await;

        let new_path = ProjectConfig {
            project_name: "JavaVer".to_string(),
            mc_version: "1.20.1".to_string(),
            java_path: Some("/new/java".to_string()),
            java_version: Some(21),
            ..ProjectConfig::default()
        };
        let saved = save_project_settings(&state, new_path)
            .await
            .expect("сохранение с новым java_path и пробой");

        assert_eq!(
            saved.java_version,
            Some(21),
            "версия пробы выбранной JDK сохраняется вместе с новым путём"
        );

        let from_disk = load_config("JavaVer").await.expect("чтение конфига");
        assert_eq!(
            from_disk.java_version,
            Some(21),
            "проба персистится в конфиг проекта и переживает перезапуск"
        );
    }

    #[tokio::test]
    async fn settings_save_rejects_project_name_substitution() {
        let (guard, state) = seeded_global_state(
            "settings_name_substitution",
            ProjectConfig {
                project_name: "Alpha".to_string(),
                mc_version: "1.20.1".to_string(),
                max_memory: "-Xmx4G".to_string(),
                ..ProjectConfig::default()
            },
        )
        .await;

        let payload = ProjectConfig {
            project_name: "Beta".to_string(),
            mc_version: "1.20.1".to_string(),
            max_memory: "-Xmx8G".to_string(),
            ..ProjectConfig::default()
        };
        let error = save_project_settings(&state, payload)
            .await
            .expect_err("подмена имени проекта должна отклоняться");

        let typed = error
            .chain()
            .find_map(|cause| cause.downcast_ref::<LauncherError>());
        assert!(
            matches!(typed, Some(LauncherError::ProjectSettingsMismatch(..))),
            "ошибка должна быть типизированной: {error:?}"
        );

        let config_dir = guard.root().join("project").join("config");
        assert!(
            !config_dir.join("Beta.toml").exists(),
            "TOML чужого проекта не должен создаваться"
        );
        let stored = load_config("Alpha").await.expect("чтение конфига Alpha");
        assert_eq!(
            stored.max_memory, "-Xmx4G",
            "исходный конфиг не должен перезаписываться"
        );
        let active = state.lock().await.project_config.clone();
        assert_eq!(
            active.project_name, "Alpha",
            "активный проект не должен подменяться в памяти"
        );
    }

    #[tokio::test]
    async fn settings_save_preserves_server_fields_of_online_profile() {
        let (_guard, state) = seeded_global_state(
            "settings_server_fields",
            ProjectConfig {
                project_name: "Online".to_string(),
                mc_version: "1.20.1".to_string(),
                online: true,
                initialized: true,
                server_url: Some("https://real.example.com".to_string()),
                sync_folders: vec!["mods".to_string(), "configs".to_string()],
                additive_folders: vec!["resourcepacks".to_string()],
                ..ProjectConfig::default()
            },
        )
        .await;

        let payload = ProjectConfig {
            project_name: "Online".to_string(),
            mc_version: "1.20.1".to_string(),
            online: false,
            initialized: false,
            server_url: Some("https://evil.example.com".to_string()),
            sync_folders: Vec::new(),
            additive_folders: Vec::new(),
            max_memory: "-Xmx8G".to_string(),
            ..ProjectConfig::default()
        };
        let saved = save_project_settings(&state, payload)
            .await
            .expect("сохранение настроек");

        assert_eq!(
            saved.max_memory, "-Xmx8G",
            "пользовательские настройки применяются"
        );
        assert!(saved.online, "online не должен перезаписываться входом");
        assert!(
            saved.initialized,
            "initialized не должен перезаписываться входом"
        );
        assert_eq!(
            saved.server_url.as_deref(),
            Some("https://real.example.com"),
            "server_url не должен перезаписываться входом"
        );
        assert_eq!(
            saved.sync_folders,
            vec!["mods".to_string(), "configs".to_string()],
            "syncFolders управляется сервером и не перезаписывается формой"
        );
        assert_eq!(
            saved.additive_folders,
            vec!["resourcepacks".to_string()],
            "additiveFolders управляется сервером и не перезаписывается формой"
        );

        let from_disk = load_config("Online").await.expect("чтение конфига с диска");
        assert!(from_disk.online);
        assert!(from_disk.initialized);
        assert_eq!(
            from_disk.server_url.as_deref(),
            Some("https://real.example.com")
        );
        assert_eq!(
            from_disk.additive_folders,
            vec!["resourcepacks".to_string()]
        );
    }
}
