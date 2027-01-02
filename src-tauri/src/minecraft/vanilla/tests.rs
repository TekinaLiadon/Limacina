use super::*;

mod config_tests {
    use super::Vanilla;
    use crate::minecraft::structs::{LaunchConfig, MinecraftLoader};
    use crate::state::dto::ProjectConfig;
    use crate::test_support::{test_launch_config, LauncherDirGuard};
    use std::fs;

    const MC_VERSION: &str = "1.20.1";

    fn project() -> ProjectConfig {
        ProjectConfig {
            project_name: "Cordelia".to_string(),
            mc_version: MC_VERSION.to_string(),
            java_path: Some("java".to_string()),
            ..ProjectConfig::default()
        }
    }

    fn launch_config(dir: &LauncherDirGuard) -> LaunchConfig {
        let mut config = test_launch_config(&dir.project_dir("Cordelia"));
        config.mc_version = MC_VERSION.to_string();
        config
    }

    async fn seeded_launcher_dir(tag: &str) -> LauncherDirGuard {
        let dir = LauncherDirGuard::acquire(tag).await;
        let manifest_dir = dir.root().join("manifest");
        fs::create_dir_all(&manifest_dir).expect("директория манифестов");
        let index = serde_json::json!({
            "latest": { "release": MC_VERSION, "snapshot": MC_VERSION },
            "versions": [
                {
                    "id": MC_VERSION,
                    "url": format!("http://127.0.0.1:1/{MC_VERSION}.json"),
                    "type": "release"
                }
            ]
        });
        fs::write(manifest_dir.join("vanilla_index.json"), index.to_string())
            .expect("кеш индекса версий");
        let details = serde_json::json!({
            "id": MC_VERSION,
            "downloads": {
                "client": { "sha1": "abc", "size": 1, "url": "https://example.test/client.jar" }
            },
            "libraries": [],
            "assetIndex": {
                "id": "5",
                "sha1": "def",
                "size": 1,
                "url": "https://example.test/5.json",
                "totalSize": 1
            },
            "assets": "5",
            "mainClass": "net.minecraft.client.main.Main",
            "minecraftArguments": null,
            "arguments": { "game": [], "jvm": [] },
            "javaVersion": { "component": "java-runtime-gamma", "majorVersion": 17 }
        });
        fs::write(
            manifest_dir.join(format!("{MC_VERSION}.json")),
            details.to_string(),
        )
        .expect("кеш манифеста версии");
        dir
    }

    #[tokio::test]
    async fn config_errors_for_missing_client_jar() {
        let dir = seeded_launcher_dir("vanilla_client_jar_missing").await;
        let state = project();
        let config = launch_config(&dir);

        let error = Vanilla
            .config(&state, &config)
            .await
            .expect_err("отсутствующий клиентский jar должен прерывать подготовку запуска");

        let message = error.to_string();
        assert!(
            message.contains(&format!("{MC_VERSION}.jar")),
            "ошибка должна называть файл клиента: {message}"
        );
        assert!(
            message.contains("проверку целостности"),
            "ошибка должна подсказать проверку целостности: {message}"
        );
    }

    #[tokio::test]
    async fn config_includes_existing_client_jar_in_classpath() {
        let dir = seeded_launcher_dir("vanilla_client_jar_present").await;
        let state = project();
        let base = dir.project_dir("Cordelia");
        fs::create_dir_all(&base).expect("директория проекта");
        fs::write(base.join(format!("{MC_VERSION}.jar")), b"client").expect("клиентский jar");
        let config = launch_config(&dir);

        let game_config = Vanilla
            .config(&state, &config)
            .await
            .expect("подготовка запуска с целым клиентским jar");

        let jar = base.join(format!("{MC_VERSION}.jar"));
        assert!(
            game_config
                .classpath
                .contains(&jar.to_string_lossy().into_owned()),
            "клиентский jar должен попасть в classpath: {:?}",
            game_config.classpath
        );
    }

    #[tokio::test]
    async fn config_missing_version_keeps_manifest_parse_error() {
        let dir = seeded_launcher_dir("vanilla_manifest_missing").await;
        let mut state = project();
        state.mc_version = "9.9.9".to_string();
        let mut config = launch_config(&dir);
        config.mc_version = "9.9.9".to_string();

        let error = Vanilla
            .config(&state, &config)
            .await
            .expect_err("неизвестная версия должна прерывать подготовку запуска");

        let message = error.to_string();
        assert_eq!(
            message,
            "Не удалось обработать манифест: Не удалось получить манифест версии: Не удалось обработать манифест: Версия не найдена: 9.9.9"
        );
    }
}

mod install_phases_tests {
    use super::InstallPhases;
    use crate::minecraft::vanilla::download::{PHASE_ASSET_INDEX, PHASE_CLIENT, PHASE_NATIVES};
    use crate::minecraft::vanilla::pipeline::VanillaPhaseExecutor;
    use crate::test_support::{
        integrity_url_target, sha1_hex, write_test_zip, LauncherDirGuard, MockEnv,
    };
    use crate::utils::step_events::test_capture;
    use crate::utils::step_events::test_capture::{assert_single_terminal, TerminalExpectation};
    use crate::utils::step_events::StepChannel;
    use std::path::PathBuf;

    #[tokio::test]
    async fn fetch_intact_files_finish_step_once_as_skipped() {
        let (_dir, _capture, base) =
            test_capture::seed_intact_project_file("vanilla_fetch_intact").await;

        let mut phases = InstallPhases {
            base_path: base,
            project_name: "Cordelia".to_string(),
        };

        phases
            .fetch(
                &PHASE_CLIENT,
                vec![integrity_url_target(
                    "libraries/a.jar",
                    &sha1_hex(b"content"),
                    "http://127.0.0.1:1/a".to_string(),
                )],
            )
            .await
            .expect("фаза с целыми файлами");

        assert_single_terminal(
            PHASE_CLIENT.id,
            None,
            TerminalExpectation::Finished { skipped: true },
        );
    }

    #[tokio::test]
    async fn fetch_failed_download_fails_step_once() {
        let MockEnv { dir, mut server } = MockEnv::acquire("vanilla_fetch_failed").await;
        let _capture = test_capture::CaptureGuard::new();
        server
            .mock("GET", "/libs/a.jar")
            .with_status(404)
            .create_async()
            .await;
        let base = dir.project_dir("Cordelia");

        let mut phases = InstallPhases {
            base_path: base,
            project_name: "Cordelia".to_string(),
        };

        let error = phases
            .fetch(
                &PHASE_CLIENT,
                vec![integrity_url_target(
                    "libraries/a.jar",
                    &sha1_hex(b"good jar"),
                    format!("{}/libs/a.jar", server.url()),
                )],
            )
            .await
            .expect_err("неудачное скачивание должно прерывать фазу");

        assert!(
            error.to_string().contains("Не удалось скачать файлы"),
            "неожиданная ошибка: {error}"
        );
        assert_single_terminal(PHASE_CLIENT.id, None, TerminalExpectation::Failed);
    }

    fn phases(base: PathBuf) -> InstallPhases {
        InstallPhases {
            base_path: base,
            project_name: "Cordelia".to_string(),
        }
    }

    #[tokio::test]
    async fn natives_phase_extracts_archives_and_finishes_step() {
        let dir = LauncherDirGuard::acquire("vanilla_natives_phase").await;
        let _capture = test_capture::CaptureGuard::new();
        let base = dir.project_dir("Cordelia");
        write_test_zip(
            &base.join("libraries/lwjgl-natives.jar"),
            &[("liblwjgl.so", b"so bytes".as_slice())],
        );

        phases(base.clone())
            .natives(
                "1.20.1",
                vec![(PathBuf::from("libraries/lwjgl-natives.jar"), None)],
            )
            .await
            .expect("фаза natives распаковывает архив");

        assert_eq!(
            std::fs::read(base.join("natives/liblwjgl.so")).expect("natives распакованы"),
            b"so bytes"
        );
        assert_single_terminal(
            PHASE_NATIVES.id,
            Some(StepChannel::Launch),
            TerminalExpectation::Finished { skipped: false },
        );
    }

    #[tokio::test]
    async fn asset_index_intact_finishes_step_once_as_skipped() {
        let dir = LauncherDirGuard::acquire("vanilla_index_intact").await;
        let _capture = test_capture::CaptureGuard::new();
        let base = dir.project_dir("Cordelia");
        let index_json = r#"{"objects": {}}"#;
        let rel = PathBuf::from("assets/indexes/5.json");
        std::fs::create_dir_all(base.join(&rel).parent().unwrap()).expect("директория индекса");
        std::fs::write(base.join(&rel), index_json).expect("целый индекс");

        phases(base)
            .asset_index(integrity_url_target(
                rel.to_string_lossy().as_ref(),
                &sha1_hex(index_json.as_bytes()),
                "http://127.0.0.1:1/index".to_string(),
            ))
            .await
            .expect("фаза индекса ассетов по целому файлу");

        assert_single_terminal(
            PHASE_ASSET_INDEX.id,
            None,
            TerminalExpectation::Finished { skipped: true },
        );
    }

    #[tokio::test]
    async fn asset_index_failed_download_fails_step_once() {
        let MockEnv { dir, mut server } = MockEnv::acquire("vanilla_index_failed").await;
        let _capture = test_capture::CaptureGuard::new();
        server
            .mock("GET", "/index.json")
            .with_status(404)
            .create_async()
            .await;

        let error = phases(dir.project_dir("Cordelia"))
            .asset_index(integrity_url_target(
                "assets/indexes/5.json",
                &sha1_hex(b"index"),
                format!("{}/index.json", server.url()),
            ))
            .await
            .expect_err("неудачное скачивание индекса должно прерывать фазу");

        assert!(
            error.to_string().contains("Не удалось скачать файлы"),
            "неожиданная ошибка: {error}"
        );
        assert_single_terminal(PHASE_ASSET_INDEX.id, None, TerminalExpectation::Failed);
    }

    #[tokio::test]
    async fn asset_index_unparseable_file_fails_step_once() {
        let dir = LauncherDirGuard::acquire("vanilla_index_corrupt").await;
        let _capture = test_capture::CaptureGuard::new();
        let base = dir.project_dir("Cordelia");
        let broken_json = b"not json at all";
        let rel = PathBuf::from("assets/indexes/5.json");
        std::fs::create_dir_all(base.join(&rel).parent().unwrap()).expect("директория индекса");
        std::fs::write(base.join(&rel), broken_json).expect("непарсящийся индекс");

        let error = phases(base)
            .asset_index(integrity_url_target(
                rel.to_string_lossy().as_ref(),
                &sha1_hex(broken_json),
                "http://127.0.0.1:1/index".to_string(),
            ))
            .await
            .expect_err("битый индекс должен прерывать фазу после проверки хеша");

        assert!(
            error
                .to_string()
                .contains("Не удалось разобрать индекс ресурсов"),
            "неожиданная ошибка: {error}"
        );
        assert_single_terminal(PHASE_ASSET_INDEX.id, None, TerminalExpectation::Failed);
    }
}
