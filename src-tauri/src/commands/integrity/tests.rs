use super::*;

mod collect_targets_tests {
    use super::collect_launcher_server_targets;
    use crate::utils::errors::LauncherError;
    use crate::utils::integrity::{HashKind, TargetDownload};
    use std::collections::HashMap;

    #[test]
    fn targets_are_built_from_safe_keys() {
        let list: HashMap<String, String> = HashMap::from([
            ("config/file.json".to_string(), "hash-1".to_string()),
            ("mods/simple.jar".to_string(), "hash-2".to_string()),
        ]);

        let targets = collect_launcher_server_targets(&list).expect("безопасные ключи");

        assert_eq!(targets.len(), 2);
        for target in &targets {
            let key = target.rel_path.to_string_lossy().into_owned();
            assert_eq!(
                list.get(&key).map(String::as_str),
                Some(target.hash.as_str()),
                "хеш ключа {key:?} должен сохраниться"
            );
            assert!(matches!(target.hash_kind, HashKind::Sha1));
            assert!(matches!(
                &target.download,
                TargetDownload::LauncherServer { key: download_key }
                    if *download_key == key
            ));
        }
    }

    #[test]
    fn traversal_keys_are_rejected() {
        for key in ["../evil.txt", "/abs/path", "a/../../b", "C:/windows/evil"] {
            let list: HashMap<String, String> =
                HashMap::from([(key.to_string(), "hash".to_string())]);

            let error = match collect_launcher_server_targets(&list) {
                Ok(_) => panic!("traversal-ключ {key:?} должен отклоняться"),
                Err(error) => error,
            };
            assert!(
                matches!(
                    error.downcast_ref::<LauncherError>(),
                    Some(LauncherError::InvalidModFilename(_))
                ),
                "ключ {key:?} должен давать InvalidModFilename: {error}"
            );
        }
    }
}

mod sync_endpoint_tests {
    use super::check_mods_integrity;
    use crate::state::dto::{GlobalState, ProjectConfig, SessionTokens};
    use crate::test_support::{sha1_hex, MockEnv};
    use mockito::Matcher;
    use serde_json::json;
    use tokio::sync::Mutex;

    #[tokio::test]
    async fn integrity_reads_sync_list_without_legacy_mods_endpoint() {
        let MockEnv {
            dir, mut server, ..
        } = MockEnv::acquire("integrity_sync_endpoint").await;
        let mod_bytes = b"core mod".to_vec();
        let config_bytes = b"server config".to_vec();
        let sync_mock = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(
                json!({
                    "mods/core.jar": sha1_hex(&mod_bytes),
                    "configs/server.json": sha1_hex(&config_bytes),
                })
                .to_string(),
            )
            .create_async()
            .await;
        let legacy_mock = server
            .mock("GET", "/v1/launcher/files/mods")
            .expect(0)
            .with_status(200)
            .with_body("{}")
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("mods")).unwrap();
        std::fs::create_dir_all(base.join("configs")).unwrap();
        std::fs::write(base.join("mods/core.jar"), &mod_bytes).unwrap();
        std::fs::write(base.join("configs/server.json"), &config_bytes).unwrap();

        let project = ProjectConfig {
            project_name: "Cordelia".to_string(),
            mc_version: "1.20.1".to_string(),
            online: true,
            server_url: Some(server.url()),
            ..ProjectConfig::default()
        };
        let state = Mutex::new(GlobalState {
            project_config: project.clone(),
            session: Some(SessionTokens {
                access_token: "test-token".to_string(),
                uuid: String::new(),
                username: "tester".to_string(),
                project_name: "Cordelia".to_string(),
            }),
            ..GlobalState::default()
        });

        let report = check_mods_integrity(&project, &state)
            .await
            .expect("проверка целостности синхронизируемых папок");

        assert_eq!(report.total, 2);
        assert_eq!(report.broken, 0);
        assert!(report.failed.is_empty());
        sync_mock.assert_async().await;
        legacy_mock.assert_async().await;
    }
}
