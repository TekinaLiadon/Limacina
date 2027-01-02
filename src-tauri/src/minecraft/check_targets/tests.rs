use super::*;

use super::check_natives_integrity;
use crate::minecraft::vanilla::download::collect_natives_to_extract;
use crate::test_support::{version_manifest, write_test_zip, LauncherDirGuard};
use crate::utils::env_info::get_current_os;
use serde_json::json;

#[tokio::test]
async fn integrity_natives_phase_extracts_and_reports_extraction_failure() {
    let dir = LauncherDirGuard::acquire("integrity_natives").await;
    let base = dir.project_dir("Cordelia");

    let natives_jar = base.join("libraries/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-test.jar");
    write_test_zip(&natives_jar, &[("liblwjgl.so", b"so bytes".as_slice())]);

    let os = get_current_os();
    let manifest = version_manifest(json!([
        {
            "name": "org.lwjgl:lwjgl:3.2.2",
            "downloads": {
                "artifact": {
                    "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar",
                    "sha1": "8ad6294407e15780b43e84929c40e4c5e997972e",
                    "size": 1,
                    "url": ""
                },
                "classifiers": {
                    format!("natives-{os}"): {
                        "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-test.jar",
                        "sha1": "ae7976827ca2a3741f6b9a843a89bacd637af350",
                        "size": 1,
                        "url": "https://example.invalid/natives.jar"
                    }
                }
            },
            "natives": { os: format!("natives-{os}") }
        }
    ]));

    let report = check_natives_integrity(
        &base,
        collect_natives_to_extract(&manifest).expect("список natives"),
        &manifest.id,
    )
    .await
    .expect("фаза natives проверки целостности");

    assert!(report.failed.is_empty());
    assert_eq!(report.total, 1);
    assert_eq!(
        std::fs::read(base.join("natives/liblwjgl.so")).unwrap(),
        b"so bytes"
    );

    std::fs::remove_file(&natives_jar).unwrap();

    let report = check_natives_integrity(
        &base,
        collect_natives_to_extract(&manifest).expect("список natives"),
        &manifest.id,
    )
    .await
    .expect("отчёт фазы natives при совпадающей версии");

    assert!(
        report.failed.is_empty(),
        "при совпадающем маркере версии распаковка пропускается: {report:?}"
    );
    assert_eq!(
        std::fs::read(base.join("natives/liblwjgl.so")).unwrap(),
        b"so bytes"
    );

    let report = check_natives_integrity(
        &base,
        collect_natives_to_extract(&manifest).expect("список natives"),
        "1.20.1",
    )
    .await
    .expect("отчёт фазы natives при смене версии");

    assert_eq!(report.failed, vec!["natives".to_string()]);
    assert_eq!(
        report.total, 1,
        "фаза natives считается одной единицей отчёта"
    );
    assert_eq!(
        report.broken, 1,
        "числа отчёта должны быть согласованы: total == broken при полном сбое фазы"
    );
    let natives_clean = std::fs::read_dir(base.join("natives"))
        .map(|mut entries| entries.next().is_none())
        .unwrap_or(true);
    assert!(
        natives_clean,
        "после неудачной распаковки папка natives должна остаться пустой"
    );
}

mod step_event_tests {
    use super::{check_minecraft_integrity, IntegrityPhases};
    use crate::minecraft::vanilla::download::PHASE_ASSET_INDEX;
    use crate::minecraft::vanilla::pipeline::VanillaPhaseExecutor;
    use crate::state::dto::ProjectConfig;
    use crate::test_support::{integrity_url_target, sha1_hex, LauncherDirGuard, MockEnv};
    use crate::utils::step_events::test_capture;
    use crate::utils::step_events::test_capture::{assert_single_terminal, TerminalExpectation};
    use crate::utils::step_events::StepChannel;

    fn seed_vanilla_index_cache(dir: &LauncherDirGuard) {
        let manifest_dir = dir.root().join("manifest");
        std::fs::create_dir_all(&manifest_dir).expect("каталог манифестов");
        std::fs::write(
            manifest_dir.join("vanilla_index.json"),
            r#"{"latest": {"release": "1.20.1", "snapshot": "1.20.1"}, "versions": [{"id": "1.20.1", "url": "http://127.0.0.1:1/1.20.1.json", "type": "release"}]}"#,
        )
        .expect("кэш индекса версий");
    }

    #[tokio::test]
    async fn manifest_load_failure_fails_manifest_step() {
        let dir = LauncherDirGuard::acquire("integrity_manifest_fail").await;
        let _capture = test_capture::CaptureGuard::new();
        seed_vanilla_index_cache(&dir);

        let project = ProjectConfig {
            project_name: "Cordelia".to_string(),
            mc_version: "9.9.9".to_string(),
            ..ProjectConfig::default()
        };
        let error = check_minecraft_integrity(&project)
            .await
            .expect_err("неизвестная версия должна прерывать проверку");

        assert!(
            error.to_string().contains("Версия не найдена"),
            "неожиданная ошибка: {error}"
        );
        assert_single_terminal(
            "mc.manifest",
            Some(StepChannel::Integrity),
            TerminalExpectation::Failed,
        );
    }

    #[tokio::test]
    async fn asset_index_download_failure_surfaces_original_error_and_keeps_report() {
        let MockEnv { dir, mut server } = MockEnv::acquire("integrity_index_fail").await;
        let _capture = test_capture::CaptureGuard::new();
        server
            .mock("GET", "/index.json")
            .with_status(404)
            .create_async()
            .await;

        let mut phases = IntegrityPhases {
            base_path: dir.project_dir("Cordelia"),
            report: Default::default(),
        };
        let error = phases
            .asset_index(integrity_url_target(
                "assets/indexes/5.json",
                &sha1_hex(b"index"),
                format!("{}/index.json", server.url()),
            ))
            .await
            .expect_err("неудачное скачивание индекса должно прерывать фазу");

        assert!(
            error
                .to_string()
                .contains("Не удалось восстановить индекс ассетов"),
            "ошибка должна называть сбой скачивания, а не чтения: {error}"
        );
        assert_eq!(
            phases.report.failed,
            vec!["assets/indexes/5.json".to_string()],
            "накопленный отчёт не должен теряться при сбое фазы"
        );
        assert_single_terminal(
            PHASE_ASSET_INDEX.id,
            Some(StepChannel::Integrity),
            TerminalExpectation::Failed,
        );
    }

    #[tokio::test]
    async fn check_integrity_returns_partial_report_when_asset_index_download_fails() {
        let MockEnv { dir, mut server } = MockEnv::acquire("integrity_partial_report").await;
        let _capture = test_capture::CaptureGuard::new();
        seed_vanilla_index_cache(&dir);

        let client_jar = b"client jar bytes".to_vec();
        server
            .mock("GET", "/client.jar")
            .with_status(200)
            .with_body(client_jar.clone())
            .create_async()
            .await;
        server
            .mock("GET", "/index.json")
            .with_status(404)
            .create_async()
            .await;

        std::fs::write(
            dir.root().join("manifest").join("1.20.1.json"),
            serde_json::json!({
                "id": "1.20.1",
                "downloads": {
                    "client": {
                        "sha1": sha1_hex(&client_jar),
                        "size": 1,
                        "url": format!("{}/client.jar", server.url())
                    }
                },
                "libraries": [],
                "assetIndex": {
                    "id": "5",
                    "sha1": sha1_hex(b"index"),
                    "size": 1,
                    "url": format!("{}/index.json", server.url()),
                    "totalSize": 1
                },
                "assets": "5",
                "mainClass": "net.minecraft.client.main.Main"
            })
            .to_string(),
        )
        .expect("кэш манифеста версии");

        let project = ProjectConfig {
            project_name: "Cordelia".to_string(),
            mc_version: "1.20.1".to_string(),
            ..ProjectConfig::default()
        };
        let report = check_minecraft_integrity(&project)
            .await
            .expect("сбой скачивания индекса должен возвращать частичный отчёт, а не ошибку");

        assert!(
            report.failed.contains(&"assets/indexes/5.json".to_string()),
            "отчёт должен содержать сбой индекса ассетов: {:?}",
            report.failed
        );
        assert!(report.repaired >= 1, "успешные фазы должны попасть в отчёт");
        assert_single_terminal(
            PHASE_ASSET_INDEX.id,
            Some(StepChannel::Integrity),
            TerminalExpectation::Failed,
        );
    }
}
