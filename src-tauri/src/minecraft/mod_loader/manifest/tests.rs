use super::*;

mod latest_version_tests {
    use super::*;
    use crate::test_support::version_mod;

    #[test]
    fn latest_list_version_picks_max_for_mc_version() {
        let versions = vec![
            version_mod("1.20.1-47.1.0"),
            version_mod("1.20.1-47.2.0"),
            version_mod("1.20.4-49.0.0"),
        ];

        let latest = latest_list_version(&versions, "1.20.1", "Forge").expect("последняя версия");

        assert_eq!(latest, "47.2.0");
    }

    #[test]
    fn latest_list_version_errors_when_mc_version_missing() {
        let versions = vec![version_mod("1.20.1-47.1.0")];

        let result = latest_list_version(&versions, "1.19.4", "Forge");

        assert!(result.is_err());
    }

    #[test]
    fn latest_version_matching_supports_optional_prefix() {
        let fabric = vec![
            version_mod("0.15.11"),
            version_mod("0.16.9"),
            version_mod("0.16.10"),
        ];
        assert_eq!(
            latest_version_matching(&fabric, None).as_deref(),
            Some("0.16.10")
        );

        let forge = vec![
            version_mod("1.20.1-47.1.0"),
            version_mod("1.20.1-47.2.0"),
            version_mod("1.20.4-49.0.0"),
        ];
        assert_eq!(
            latest_version_matching(&forge, Some("1.20.1-")).as_deref(),
            Some("47.2.0")
        );
        assert_eq!(latest_version_matching(&forge, Some("1.19.4-")), None);
        assert_eq!(latest_version_matching(&[], None), None);
    }

    #[test]
    fn transform_loader_manifest_orders_versions_deterministically() {
        let mut index = LoaderIndex::new();
        index.insert("1.20.1".to_string(), vec!["47.1.0".to_string()]);
        index.insert("1.7.10".to_string(), vec!["10.13.4".to_string()]);
        index.insert("1.21".to_string(), vec!["21.0.143".to_string()]);

        let first: Vec<String> = transform_loader_manifest(index.clone(), |id, _| id.to_string())
            .into_iter()
            .map(|v| v.id)
            .collect();
        let second: Vec<String> = transform_loader_manifest(index, |id, _| id.to_string())
            .into_iter()
            .map(|v| v.id)
            .collect();

        assert_eq!(first, second);
        assert_eq!(
            first,
            vec![
                "1.20.1-47.1.0".to_string(),
                "1.21-21.0.143".to_string(),
                "1.7.10-10.13.4".to_string()
            ]
        );
    }
}

mod find_loader_version_tests {
    use super::*;
    use crate::test_support::version_mod;

    #[test]
    fn find_loader_version_returns_matching_entry() {
        let versions = vec![version_mod("1.20.1-47.1.0"), version_mod("1.20.1-47.2.0")];

        let found = find_loader_version(&versions, "1.20.1-47.2.0").expect("версия найдена");

        assert_eq!(found.id, "1.20.1-47.2.0");
    }

    #[test]
    fn find_loader_version_errors_on_missing_id() {
        let versions = vec![version_mod("1.20.1-47.1.0")];

        let error =
            find_loader_version(&versions, "1.20.1-47.2.0").expect_err("версия отсутствует");

        assert!(error.to_string().contains("Версия не найдена"), "{error}");
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::LoaderSetup(_))
            ),
            "ожидается LoaderSetup: {error}"
        );
    }

    #[test]
    fn current_loader_version_requires_selected_loader() {
        let state = ProjectConfig {
            mc_version: "1.20.1".to_string(),
            ..ProjectConfig::default()
        };

        let error = current_loader_version(&state, &[]).expect_err("лоадер не выбран");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::LoaderNotSelected)
            ),
            "ожидается LoaderNotSelected: {error}"
        );
    }
}

mod loader_libraries_tests {
    use super::installer_artifacts_missing;
    use super::loader_libraries;
    use super::{Artifact, Downloads, Library};
    use crate::minecraft::mod_loader::neoforge::manifest::NEOFORGE_MAVEN_BASE;
    use crate::test_support::LauncherDirGuard;

    fn library(name: &str, path: &str, url: &str) -> Library {
        Library {
            name: name.to_string(),
            downloads: Downloads {
                artifact: Artifact {
                    path: path.to_string(),
                    url: url.to_string(),
                    sha1: "hash-1".to_string(),
                    size: 1,
                },
            },
        }
    }

    #[test]
    fn libraries_keep_manifest_path_and_hash() {
        let mods = loader_libraries(
            vec![library(
                "org.ow2.asm:asm-util:9.7@jar",
                "org/ow2/asm/asm-util/9.7/asm-util-9.7.jar",
                "",
            )],
            NEOFORGE_MAVEN_BASE,
        )
        .expect("библиотеки лоадера");

        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].path, "org/ow2/asm/asm-util/9.7/asm-util-9.7.jar");
        assert_eq!(mods[0].hash, "hash-1");
    }

    #[test]
    fn libraries_build_classifier_aware_fallback_url() {
        let mods = loader_libraries(
            vec![library("net.neoforged:mergetool:2.0.3:api@jar", "", "")],
            NEOFORGE_MAVEN_BASE,
        )
        .expect("библиотеки лоадера");

        assert_eq!(
            mods[0].url,
            "https://maven.neoforged.net/releases/net/neoforged/mergetool/2.0.3/mergetool-2.0.3-api.jar",
            "fallback-URL строится от продовой базы с /releases, иначе maven отдаёт 404"
        );
    }

    #[tokio::test]
    async fn installer_artifacts_missing_detects_absent_local_library() {
        let dir = LauncherDirGuard::acquire("installer_artifacts_missing").await;
        let base = dir.project_dir("Proj");
        let libraries = vec![library(
            "net.minecraftforge:forge:1.16.5-36.2.42",
            "net/minecraftforge/forge/1.16.5-36.2.42/forge-1.16.5-36.2.42.jar",
            "",
        )];

        assert!(
            installer_artifacts_missing(&base, &libraries)
                .await
                .expect("проверка отсутствующей библиотеки"),
            "отсутствующий артефакт без URL должен требовать запуска инсталлера"
        );

        let rel_path = "libraries/net/minecraftforge/forge/1.16.5-36.2.42";
        std::fs::create_dir_all(base.join(rel_path)).unwrap();
        std::fs::write(
            base.join(rel_path).join("forge-1.16.5-36.2.42.jar"),
            b"shim",
        )
        .unwrap();

        assert!(
            !installer_artifacts_missing(&base, &libraries)
                .await
                .expect("проверка лежащей библиотеки"),
            "лежащий артефакт без URL не должен требовать запуска инсталлера"
        );
    }

    #[tokio::test]
    async fn installer_artifacts_missing_ignores_downloadable_libraries() {
        let dir = LauncherDirGuard::acquire("installer_artifacts_downloadable").await;
        let base = dir.project_dir("Proj");
        let libraries = vec![library(
            "net.fabricmc:fabric-loader:0.16.9",
            "",
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar",
        )];

        assert!(
            !installer_artifacts_missing(&base, &libraries)
                .await
                .expect("проверка скачиваемой библиотеки"),
            "библиотеки с URL скачиваются обычным путём"
        );
    }
}

mod loader_manifest_path_tests {
    use super::loader_manifest_path;

    #[test]
    fn loader_manifest_path_rejects_traversal_version() {
        let error = loader_manifest_path("forge", "../../evil")
            .expect_err("версия лоадера с обходом пути должна быть отклонена");
        assert!(
            error
                .to_string()
                .contains("Некорректное значение версии лоадера"),
            "ошибка должна объяснять проблему: {error}"
        );
        assert!(loader_manifest_path("forge", "..\\evil").is_err());
    }

    #[test]
    fn loader_manifest_path_accepts_normal_version() {
        let path = loader_manifest_path("forge", "47.2.0").expect("валидная версия лоадера");
        assert!(path
            .to_string_lossy()
            .ends_with("manifest/forge_47.2.0.json"));
    }
}

mod loader_manifest_apply_tests {
    use super::*;
    use crate::minecraft::mod_loader::forge::manifest::{FORGE_MANIFEST_PREFIX, FORGE_MAVEN_BASE};
    use crate::state::dto::ProjectConfig;
    use crate::test_support::{
        loader_manifest_json, version_mod, write_loader_manifest, LauncherDirGuard,
    };

    fn forge_state(loader_version: Option<&str>) -> ProjectConfig {
        ProjectConfig {
            mc_version: "1.20.1".to_string(),
            loader_version: loader_version.map(str::to_string),
            ..ProjectConfig::default()
        }
    }

    #[tokio::test]
    async fn modify_loader_manifest_updates_only_matching_entry() {
        let _guard = LauncherDirGuard::acquire("loader_manifest_modify").await;
        write_loader_manifest(
            _guard.root(),
            "forge_47.2.0",
            &loader_manifest_json(
                "47.2.0",
                "cpw.mods.bootstraplauncher.BootstrapLauncher",
                serde_json::json!([]),
            ),
        );

        let mut manifest = vec![version_mod("1.20.1-47.2.0"), version_mod("1.20.1-47.1.3")];
        modify_loader_manifest(
            FORGE_MANIFEST_PREFIX,
            "47.2.0",
            FORGE_MAVEN_BASE,
            &mut manifest,
        )
        .await
        .expect("применение манифеста лоадера");

        assert_eq!(
            manifest[0].main_class, "cpw.mods.bootstraplauncher.BootstrapLauncher",
            "совпадающая запись получает main_class из манифеста"
        );
        assert!(
            manifest[1].main_class.is_empty(),
            "чужая запись не должна затрагиваться"
        );
    }

    #[tokio::test]
    async fn modify_loader_manifest_errors_on_missing_target_entry() {
        let _guard = LauncherDirGuard::acquire("loader_manifest_skip").await;
        write_loader_manifest(
            _guard.root(),
            "forge_47.2.0",
            &loader_manifest_json(
                "47.2.0",
                "cpw.mods.bootstraplauncher.BootstrapLauncher",
                serde_json::json!([]),
            ),
        );

        let mut manifest = vec![version_mod("1.20.1-47.1.3")];
        let error = modify_loader_manifest(
            FORGE_MANIFEST_PREFIX,
            "47.2.0",
            FORGE_MAVEN_BASE,
            &mut manifest,
        )
        .await
        .expect_err("ненайденный target_id должен давать явную ошибку, а не silent-skip");

        assert!(
            error.to_string().contains("нет записи 1.20.1-47.2.0"),
            "ошибка должна называть отсутствующую запись: {error}"
        );
        assert!(
            manifest[0].main_class.is_empty(),
            "чужая запись не должна затрагиваться"
        );
    }

    #[tokio::test]
    async fn apply_installed_manifest_requires_cached_manifest_file() {
        let _guard = LauncherDirGuard::acquire("loader_manifest_apply").await;

        let mut untouched = vec![version_mod("1.20.1-47.2.0")];
        apply_installed_manifest(
            &forge_state(None),
            FORGE_MANIFEST_PREFIX,
            FORGE_MAVEN_BASE,
            &mut untouched,
        )
        .await
        .expect("без выбранной версии лоадера — no-op");
        assert!(untouched[0].main_class.is_empty());

        let mut missing = vec![version_mod("1.20.1-47.2.0")];
        apply_installed_manifest(
            &forge_state(Some("99.0.0")),
            FORGE_MANIFEST_PREFIX,
            FORGE_MAVEN_BASE,
            &mut missing,
        )
        .await
        .expect("незакэшированный манифест — тихий пропуск");
        assert!(missing[0].main_class.is_empty());

        write_loader_manifest(
            _guard.root(),
            "forge_47.2.0",
            &loader_manifest_json(
                "47.2.0",
                "cpw.mods.bootstraplauncher.BootstrapLauncher",
                serde_json::json!([]),
            ),
        );
        let mut present = vec![version_mod("1.20.1-47.2.0")];
        apply_installed_manifest(
            &forge_state(Some("47.2.0")),
            FORGE_MANIFEST_PREFIX,
            FORGE_MAVEN_BASE,
            &mut present,
        )
        .await
        .expect("закэшированный манифест применяется");
        assert_eq!(
            present[0].main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
    }
}

mod read_installer_manifest_tests {
    use super::loader_manifest_path;
    use super::read_installer_manifest;
    use crate::minecraft::mod_loader::forge::manifest::{FORGE_MANIFEST_PREFIX, FORGE_MAVEN_BASE};
    use crate::test_support::{loader_manifest_json, version_mod, LauncherDirGuard};

    async fn write_manifest_file(version: &str, content: &str) -> std::path::PathBuf {
        let path = loader_manifest_path(FORGE_MANIFEST_PREFIX, version).expect("путь манифеста");
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.unwrap();
        }
        tokio::fs::write(&path, content).await.unwrap();
        path
    }

    #[tokio::test]
    async fn corrupt_installer_manifest_is_deleted_and_reports_absent() {
        let _guard = LauncherDirGuard::acquire("loader_manifest_corrupt_read").await;
        let path = write_manifest_file("47.2.0", "{ broken").await;

        let manifest = read_installer_manifest(FORGE_MANIFEST_PREFIX, "47.2.0")
            .await
            .expect("битый манифест — отсутствие, а не ошибка парсинга");

        assert!(manifest.is_none());
        assert!(!path.exists(), "битый манифест должен удаляться");
    }

    #[tokio::test]
    async fn valid_installer_manifest_is_parsed_and_kept() {
        let _guard = LauncherDirGuard::acquire("loader_manifest_valid_read").await;
        let body = loader_manifest_json(
            "47.2.0",
            "cpw.mods.bootstraplauncher.BootstrapLauncher",
            serde_json::json!([]),
        )
        .to_string();
        let path = write_manifest_file("47.2.0", &body).await;

        let manifest = read_installer_manifest(FORGE_MANIFEST_PREFIX, "47.2.0")
            .await
            .expect("валидный манифест читается");

        assert!(manifest.is_some());
        assert!(path.exists(), "валидный манифест не должен удаляться");
    }

    #[tokio::test]
    async fn missing_installer_manifest_is_absent_not_error() {
        let _guard = LauncherDirGuard::acquire("loader_manifest_missing_read").await;

        let manifest = read_installer_manifest(FORGE_MANIFEST_PREFIX, "47.2.0")
            .await
            .expect("отсутствующий манифест — не ошибка");

        assert!(manifest.is_none());
    }

    #[tokio::test]
    async fn modify_loader_manifest_skips_corrupt_manifest_without_changes() {
        let _guard = LauncherDirGuard::acquire("loader_manifest_corrupt_modify").await;
        let path = write_manifest_file("47.2.0", "{ broken").await;

        let mut manifest = vec![version_mod("1.20.1-47.2.0")];
        super::modify_loader_manifest(
            FORGE_MANIFEST_PREFIX,
            "47.2.0",
            FORGE_MAVEN_BASE,
            &mut manifest,
        )
        .await
        .expect("битый манифест не должен ломать список версий");

        assert!(manifest[0].main_class.is_empty(), "записи не тронуты");
        assert!(!path.exists(), "битый манифест должен удаляться");
    }
}
