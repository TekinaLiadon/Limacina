use super::*;

mod repair_java_path_tests {
    use super::repair_stale_java_path;
    use crate::state::config::load_config;
    use crate::state::dto::{GlobalState, ProjectConfig};
    use crate::test_support::{write_fake_java_binary, LauncherDirGuard};
    use tokio::sync::Mutex;

    fn config_with_java(java_path: Option<&str>) -> ProjectConfig {
        ProjectConfig {
            project_name: "Cordelia".to_string(),
            java_path: java_path.map(str::to_string),
            ..ProjectConfig::default()
        }
    }

    async fn seeded_state(java_path: &str) -> Mutex<GlobalState> {
        let base = config_with_java(Some(java_path));
        base.save_config()
            .await
            .expect("сохранение базового конфига");
        Mutex::new(GlobalState {
            project_config: base,
            ..GlobalState::default()
        })
    }

    #[tokio::test]
    async fn keeps_untouched_config_when_java_path_exists() {
        let guard = LauncherDirGuard::acquire("repair_java_kept").await;
        let java = write_fake_java_binary(&guard.project_dir("Cordelia"), "runtime/bin/java");
        let state = seeded_state(java.to_string_lossy().as_ref()).await;

        let result = repair_stale_java_path(
            &state,
            config_with_java(Some(java.to_string_lossy().as_ref())),
        )
        .await;

        assert_eq!(
            result.java_path.as_deref(),
            Some(java.to_string_lossy().as_ref()),
            "существующий путь не должен трогаться"
        );
        let stored = load_config("Cordelia").await.expect("конфиг читается");
        assert_eq!(
            stored.java_path.as_deref(),
            Some(java.to_string_lossy().as_ref())
        );
    }

    #[tokio::test]
    async fn replaces_stale_launcher_root_path_once() {
        let guard = LauncherDirGuard::acquire("repair_java_stale").await;
        let java = write_fake_java_binary(guard.root(), "java/21/bin/java");
        let stale = "/old-launcher-root/java/21/bin/java";
        let state = seeded_state(stale).await;

        let result = repair_stale_java_path(&state, config_with_java(Some(stale))).await;

        assert_eq!(
            result.java_path.as_deref(),
            Some(java.to_string_lossy().as_ref()),
            "путь должен переезжать на актуальный корень лаунчера"
        );
        let stored = load_config("Cordelia").await.expect("конфиг читается");
        assert_eq!(
            stored.java_path.as_deref(),
            Some(java.to_string_lossy().as_ref()),
            "исправленный путь должен персиститься"
        );
    }

    #[tokio::test]
    async fn keeps_config_when_repair_has_no_candidate() {
        let _guard = LauncherDirGuard::acquire("repair_java_none").await;
        let state = seeded_state("placeholder").await;

        let result = repair_stale_java_path(&state, config_with_java(Some("/usr/bin/java"))).await;

        assert_eq!(
            result.java_path.as_deref(),
            Some("/usr/bin/java"),
            "путь без java-хвоста внутри лаунчера не чинится"
        );
    }

    #[tokio::test]
    async fn keeps_config_without_saved_java_path() {
        let _guard = LauncherDirGuard::acquire("repair_java_absent").await;
        let state = seeded_state("").await;

        let result = repair_stale_java_path(&state, config_with_java(None)).await;

        assert!(result.java_path.is_none());
    }
}

mod exit_launcher_tests {
    use super::{exit_behavior, ExitBehavior};

    #[test]
    fn exit_behavior_follows_minimize_to_tray_setting() {
        assert!(matches!(exit_behavior(true), ExitBehavior::MinimizeToTray));
        assert!(matches!(exit_behavior(false), ExitBehavior::Terminate));
    }
}

mod options_file_tests {
    use super::prepare_options_file;
    use crate::commands::game_options::OPTIONS_FILE;
    use crate::test_support::TempDir;
    use std::fs;

    fn write_options(dir: &TempDir, content: &str) {
        fs::write(dir.0.join(OPTIONS_FILE), content).expect("запись options.txt");
    }

    fn read_options(dir: &TempDir) -> String {
        fs::read_to_string(dir.0.join(OPTIONS_FILE)).expect("чтение options.txt")
    }

    #[tokio::test]
    async fn prepare_options_file_disables_narrator_and_welcome_screen() {
        let dir = TempDir::new("options_narrator_replace");
        write_options(&dir, "version:2586\nmusicVolume:0.5\nnarrator:2\nfov:70\n");

        prepare_options_file(&dir.0)
            .await
            .expect("подготовка options.txt");

        assert_eq!(
            read_options(&dir),
            "version:2586\nmusicVolume:0.5\nnarrator:0\nfov:70\nonboardAccessibility:false\n"
        );
    }

    #[tokio::test]
    async fn prepare_options_file_leaves_prepared_file_unchanged() {
        let dir = TempDir::new("options_narrator_already_off");
        let content = "version:2586\nnarrator:0\nonboardAccessibility:false\n";
        write_options(&dir, content);

        prepare_options_file(&dir.0)
            .await
            .expect("подготовка options.txt");

        assert_eq!(read_options(&dir), content);
    }

    #[tokio::test]
    async fn prepare_options_file_does_not_create_missing_file() {
        let dir = TempDir::new("options_missing");

        prepare_options_file(&dir.0)
            .await
            .expect("подготовка options.txt");

        assert!(
            !dir.0.join(OPTIONS_FILE).exists(),
            "файл options.txt создаёт сама игра"
        );
    }

    #[tokio::test]
    async fn prepare_options_file_keeps_file_without_version_untouched() {
        let dir = TempDir::new("options_without_version");
        write_options(&dir, "fov:0.5\nnarrator:2\n");

        prepare_options_file(&dir.0)
            .await
            .expect("подготовка options.txt");

        assert_eq!(
            read_options(&dir),
            "fov:0.5\nnarrator:2\n",
            "файл без ключа version игра заменяет дефолтным, патчить его нечего"
        );
    }
}

mod auto_join_tests {
    use super::apply_auto_join;
    use crate::state::dto::ProjectConfig;
    use crate::test_support::{game_config, write_servers_dat, ServersDatContainer, TempDir};
    use crate::utils::step_events::StepHandle;

    fn project_config(mc_version: &str, auto_join: bool) -> ProjectConfig {
        ProjectConfig {
            auto_join_server: auto_join,
            mc_version: mc_version.to_string(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn appends_quick_play_args_for_modern_version() {
        let dir = TempDir::new("autojoin_quickplay");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Raw);
        let mut game = game_config(&dir.0, Vec::new(), Vec::new(), Vec::new());

        apply_auto_join(
            &project_config("1.20.4", true),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect("автозаход должен примениться");

        assert!(game
            .game_args
            .contains(&"--quickPlayMultiplayer".to_string()));
        assert!(
            game.game_args
                .windows(2)
                .any(|pair| pair[0] == "--quickPlayMultiplayer"
                    && pair[1] == "play.example.com:25565")
        );
    }

    #[tokio::test]
    async fn appends_legacy_server_args_for_old_version() {
        let dir = TempDir::new("autojoin_legacy");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Raw);
        let mut game = game_config(&dir.0, Vec::new(), Vec::new(), Vec::new());

        apply_auto_join(
            &project_config("1.16.5", true),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect("автозаход должен примениться");

        assert!(game
            .game_args
            .windows(2)
            .any(|pair| pair[0] == "--server" && pair[1] == "play.example.com"));
        assert!(game
            .game_args
            .windows(2)
            .any(|pair| pair[0] == "--port" && pair[1] == "25565"));
    }

    #[tokio::test]
    async fn disabled_flag_leaves_args_untouched() {
        let dir = TempDir::new("autojoin_disabled");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Raw);
        let mut game = game_config(&dir.0, Vec::new(), Vec::new(), Vec::new());

        apply_auto_join(
            &project_config("1.20.4", false),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect("выключенный автозаход не должен давать ошибку");

        assert!(game.game_args.is_empty(), "аргументы не должны добавляться");
    }

    #[tokio::test]
    async fn missing_servers_dat_is_input_error() {
        let dir = TempDir::new("autojoin_missing");
        let mut game = game_config(&dir.0, Vec::new(), Vec::new(), Vec::new());

        let error = apply_auto_join(
            &project_config("1.20.4", true),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect_err("запуск без servers.dat должен дать ошибку");

        assert!(
            error.message.contains("в servers.dat нет серверов"),
            "ошибка должна называть причину: {}",
            error.message
        );
    }

    #[tokio::test]
    async fn garbage_servers_dat_keeps_manifest_parse_error() {
        let dir = TempDir::new("autojoin_garbage");
        std::fs::write(dir.0.join("servers.dat"), b"PK\x03\x04fake zip").expect("запись мусора");
        let mut game = game_config(&dir.0, Vec::new(), Vec::new(), Vec::new());

        let error = apply_auto_join(
            &project_config("1.20.4", true),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect_err("битый servers.dat должен дать ошибку");

        assert_eq!(error.code, "manifest_parse");
        assert!(
            error.message.contains("Не удалось обработать манифест"),
            "типизированная ошибка должна сохраниться: {}",
            error.message
        );
    }
}

mod java_major_probe_tests {
    #[cfg(unix)]
    use crate::test_support::write_executable_script;
    use crate::test_support::TempDir;
    use crate::utils::java::probe_java_major;

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_reads_major_from_java_version_banner() {
        let dir = TempDir::new("start_probe_java");
        let java = write_executable_script(
            &dir.0,
            "java",
            "#!/bin/sh\necho 'openjdk version \"21.0.1\" 2023-10-17' >&2\n",
        );
        let legacy = write_executable_script(
            &dir.0,
            "java8",
            "#!/bin/sh\necho 'openjdk version \"1.8.0_392\"' >&2\n",
        );

        assert_eq!(probe_java_major(&java).await, Some(21));
        assert_eq!(probe_java_major(&legacy).await, Some(8));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_returns_none_for_unparsable_or_missing_java() {
        let dir = TempDir::new("start_probe_java_bad");
        let garbage =
            write_executable_script(&dir.0, "not-java", "#!/bin/sh\necho 'не java' >&2\n");

        assert_eq!(probe_java_major(&garbage).await, None);
        assert_eq!(
            probe_java_major(&dir.0.join("missing")).await,
            None,
            "не запускающаяся Java не даёт версию"
        );
    }
}
