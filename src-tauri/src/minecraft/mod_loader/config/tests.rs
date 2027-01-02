use super::*;

use super::merge_classpath;
use crate::test_support::{library_mod, LauncherDirGuard};
use std::fs;

#[tokio::test]
async fn merge_classpath_uses_manifest_path_for_classified_library() {
    let dir = LauncherDirGuard::acquire("merge_classpath").await;
    let project = dir.project_dir("CpProj");
    let lib_path = project.join("libraries/org/ow2/asm/asm-util/9.7/asm-util-9.7.jar");
    fs::create_dir_all(lib_path.parent().unwrap()).unwrap();
    fs::write(&lib_path, b"jar").unwrap();
    fs::write(project.join("1.20.1-21.1.80.jar"), b"loader").unwrap();

    let libraries = vec![library_mod(
        "org.ow2.asm:asm-util:9.7@jar",
        "org/ow2/asm/asm-util/9.7/asm-util-9.7.jar",
    )];

    let classpath = merge_classpath("CpProj", "1.20.1-21.1.80", &libraries, &[])
        .await
        .expect("classpath");

    assert!(
        classpath.contains(&lib_path.to_string_lossy().into_owned()),
        "classpath должен указывать на путь из манифеста: {:?}",
        classpath
    );
    assert!(
        !classpath.iter().any(|p| p.contains("@jar")),
        "путь не должен содержать суффикс @jar: {:?}",
        classpath
    );
}

#[tokio::test]
async fn merge_classpath_errors_when_library_missing() {
    let _dir = LauncherDirGuard::acquire("merge_classpath_missing").await;

    let libraries = vec![library_mod(
        "org.ow2.asm:asm-util:9.7@jar",
        "org/ow2/asm/asm-util/9.7/asm-util-9.7.jar",
    )];

    let result = merge_classpath("CpProjMissing", "1.20.1-21.1.80", &libraries, &[]).await;

    assert!(result.is_err(), "отсутствующая библиотека — ошибка");
}

mod loader_config_tests {
    use super::{build_loader_config, LoaderConfigOptions, VanillaClientJar};
    use crate::minecraft::mod_loader::manifest::LoaderDef;
    use crate::minecraft::structs::VersionMod;
    use crate::state::dto::ProjectConfig;
    use crate::test_support::{game_config, LauncherDirGuard};
    use crate::utils::errors::LauncherError;

    fn forge_def() -> LoaderDef {
        LoaderDef {
            name: "Forge",
            metadata_url: "",
            cache_file: "forge.json",
            maven_base: "",
            manifest_prefix: "forge",
            group_versions: |_metadata| unreachable!("индекс не нужен для сборки конфига"),
            installer_url: |_mc, _loader| unreachable!("инсталлер не нужен для сборки конфига"),
        }
    }

    #[tokio::test]
    async fn missing_loader_manifest_points_to_installation_not_network() {
        let dir = LauncherDirGuard::acquire("loader_config_missing_manifest").await;
        let state = ProjectConfig {
            project_name: "CfgProj".to_string(),
            mc_version: "1.20.1".to_string(),
            loader_version: Some("47.2.0".to_string()),
            ..ProjectConfig::default()
        };
        let version = VersionMod {
            id: "1.20.1-forge-47.2.0".to_string(),
            main_class: String::new(),
            library: Vec::new(),
            url: String::new(),
        };

        let error = build_loader_config(
            &forge_def(),
            &state,
            game_config(
                &dir.project_dir("CfgProj"),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ),
            &version,
            LoaderConfigOptions {
                vanilla_client_jar: VanillaClientJar::Keep,
            },
        )
        .await
        .expect_err("без установленного лоадера сборка конфига должна падать");

        let text = error.to_string();
        assert!(
            text.contains("запустите установку"),
            "ошибка должна вести пользователя к установке, а не рассказывать про сеть: {text}"
        );
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::LoaderSetup(_))
            ),
            "ожидается типизированный LoaderSetup: {error}"
        );
    }

    #[tokio::test]
    async fn corrupt_loader_manifest_is_deleted_and_points_to_installation() {
        let dir = LauncherDirGuard::acquire("loader_config_corrupt_manifest").await;
        let path = crate::minecraft::mod_loader::manifest::loader_manifest_path("forge", "47.2.0")
            .expect("путь манифеста");
        tokio::fs::create_dir_all(path.parent().unwrap())
            .await
            .unwrap();
        tokio::fs::write(&path, "{ broken").await.unwrap();

        let state = ProjectConfig {
            project_name: "CfgProj".to_string(),
            mc_version: "1.20.1".to_string(),
            loader_version: Some("47.2.0".to_string()),
            ..ProjectConfig::default()
        };
        let version = VersionMod {
            id: "1.20.1-forge-47.2.0".to_string(),
            main_class: String::new(),
            library: Vec::new(),
            url: String::new(),
        };

        let error = build_loader_config(
            &forge_def(),
            &state,
            game_config(
                &dir.project_dir("CfgProj"),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ),
            &version,
            LoaderConfigOptions {
                vanilla_client_jar: VanillaClientJar::Keep,
            },
        )
        .await
        .expect_err("битый манифест должен вести к ошибке установки, а не парсинга");

        let text = error.to_string();
        assert!(
            text.contains("запустите установку"),
            "ошибка должна вести пользователя к установке: {text}"
        );
        assert!(!path.exists(), "битый манифест должен удаляться");
    }
}

mod loader_args_tests {
    use super::{loader_args_map, loader_game_args, loader_jvm_args, merge_game_args};
    use crate::minecraft::mod_loader::manifest::Manifest;
    use crate::test_support::{vanilla_project, LauncherDirGuard};

    fn loader_manifest(jvm: &[&str], game: &[&str], mc_arguments: Option<&str>) -> Manifest {
        Manifest {
            id: "1.20.1-forge-47.2.0".to_string(),
            arguments: serde_json::from_value(serde_json::json!({
                "game": game,
                "jvm": jvm
            }))
            .expect("аргументы манифеста"),
            minecraft_arguments: mc_arguments.map(str::to_string),
            ..Manifest::default()
        }
    }

    #[tokio::test]
    async fn jvm_args_substitute_placeholders_and_strip_classpath() {
        let dir = LauncherDirGuard::acquire("loader_args_jvm").await;
        let args_map =
            loader_args_map(&vanilla_project("ArgsJvm", "1.20.1")).expect("карта аргументов");
        let manifest = loader_manifest(
            &[
                "-DlibraryDirectory=${library_directory}",
                "-DignoreList=client-extra,${version_name}.jar",
                "-cp",
                "${classpath}",
            ],
            &[],
            None,
        );

        let jvm = loader_jvm_args(&args_map, &manifest);

        assert_eq!(
            jvm[0],
            format!(
                "-DlibraryDirectory={}",
                dir.project_dir("ArgsJvm").join("libraries").display()
            )
        );
        assert!(jvm.contains(&"-DignoreList=client-extra,1.20.1.jar".to_string()));
        assert!(!jvm.contains(&"-cp".to_string()));
        assert!(!jvm.iter().any(|arg| arg.contains("${")));
    }

    #[tokio::test]
    async fn game_args_use_arguments_and_legacy_minecraft_arguments() {
        let dir = LauncherDirGuard::acquire("loader_args_game").await;
        let args_map =
            loader_args_map(&vanilla_project("ArgsGame", "1.12.2")).expect("карта аргументов");
        let manifest = loader_manifest(
        &[],
        &["--launchTarget", "fmlclient"],
        Some(
            "--tweakClass net.minecraftforge.fml.common.launcher.FMLTweaker --gameDir ${game_directory}",
        ),
    );

        let game = loader_game_args(&args_map, &manifest);

        assert!(game.contains(&"--launchTarget".to_string()));
        assert!(game.contains(&"fmlclient".to_string()));
        assert!(game.contains(&"--tweakClass".to_string()));
        assert!(game.contains(&"net.minecraftforge.fml.common.launcher.FMLTweaker".to_string()));
        let game_dir_pos = game
            .iter()
            .position(|arg| arg == "--gameDir")
            .expect("gameDir должен быть добавлен из minecraftArguments");
        assert_eq!(
            game[game_dir_pos + 1],
            dir.project_dir("ArgsGame").display().to_string()
        );
        assert!(!game.iter().any(|arg| arg.contains("${")));
    }

    #[tokio::test]
    async fn session_placeholders_stay_literal_in_loader_map() {
        let _dir = LauncherDirGuard::acquire("loader_args_session").await;
        let args_map =
            loader_args_map(&vanilla_project("ArgsSession", "1.12.2")).expect("карта аргументов");

        assert_eq!(
            args_map.substitute_all(vec!["--username ${auth_player_name}".to_string()]),
            vec!["--username ${auth_player_name}".to_string()]
        );
    }

    #[test]
    fn merges_flag_with_value() {
        let game_args = merge_game_args(
            vec!["--existing".to_string()],
            vec!["--fml.forgeVersion".to_string(), "47.0.1".to_string()],
        );

        assert_eq!(
            game_args,
            vec![
                "--existing".to_string(),
                "--fml.forgeVersion".to_string(),
                "47.0.1".to_string()
            ]
        );
    }

    #[test]
    fn trailing_flag_without_value_is_dropped() {
        let game_args = merge_game_args(vec![], vec!["--fml.forgeVersion".to_string()]);

        assert!(
            game_args.is_empty(),
            "флаг без значения не должен добавляться"
        );
    }

    #[test]
    fn duplicate_flag_is_not_added_twice() {
        let game_args = merge_game_args(
            vec!["--flag".to_string(), "old".to_string()],
            vec!["--flag".to_string(), "new".to_string()],
        );

        assert_eq!(game_args, vec!["--flag".to_string(), "old".to_string()]);
    }

    #[test]
    fn flag_with_placeholder_value_is_skipped() {
        let game_args = merge_game_args(
            vec![],
            vec![
                "--flag".to_string(),
                "${placeholder}".to_string(),
                "--after".to_string(),
                "value".to_string(),
            ],
        );

        assert_eq!(game_args, vec!["--after".to_string(), "value".to_string()]);
    }
}
