use super::Fabric;
use crate::minecraft::process::validate_jvm_args;
use crate::minecraft::structs::{GameConfig, LibraryMod, ModLoader, VersionMod};
use crate::state::dto::ProjectConfig;
use crate::test_support::{loader_project, sha1_hex, version_mod, LauncherDirGuard, MockEnv};
use std::fs;
use std::path::PathBuf;

async fn fabric_config_case(
    project: &str,
    vanilla_config: GameConfig,
    version: &VersionMod,
) -> GameConfig {
    let state = ProjectConfig {
        project_name: project.to_string(),
        mc_version: "1.20.1".to_string(),
        ..ProjectConfig::default()
    };
    Fabric
        .config(&state, vanilla_config, version)
        .await
        .expect("конфиг Fabric")
}

#[tokio::test]
async fn fabric_setup_installs_loader_and_libraries() {
    let MockEnv { dir, mut server } = MockEnv::acquire("fabric_setup").await;

    let loader_jar = b"fabric loader jar bytes".to_vec();
    let intermediary_jar = b"intermediary jar bytes".to_vec();

    server
        .mock(
            "GET",
            "/loader/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar",
        )
        .with_status(200)
        .with_body(loader_jar.clone())
        .create_async()
        .await;
    server
        .mock(
            "GET",
            "/maven/net/fabricmc/intermediary/1.20.1/intermediary-1.20.1.jar",
        )
        .with_status(200)
        .with_body(intermediary_jar.clone())
        .create_async()
        .await;

    let state = ProjectConfig {
        project_name: "FabSetup".to_string(),
        mc_version: "1.20.1".to_string(),
        loader_version: Some("0.16.9".to_string()),
        ..ProjectConfig::default()
    };
    let manifest = vec![VersionMod {
        url: format!(
            "{}/loader/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar",
            server.url()
        ),
        id: "0.16.9".to_string(),
        main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
        library: vec![LibraryMod {
            name: "net.fabricmc:intermediary:1.20.1".to_string(),
            path: String::new(),
            url: format!(
                "{}/maven/net/fabricmc/intermediary/1.20.1/intermediary-1.20.1.jar",
                server.url()
            ),
            hash: sha1_hex(&intermediary_jar),
            size: intermediary_jar.len() as i64,
        }],
    }];

    Fabric
        .setup(&state, &manifest)
        .await
        .expect("установка Fabric");

    let project = dir.project_dir("FabSetup");
    assert_eq!(
        fs::read(project.join("0.16.9.jar")).unwrap(),
        b"fabric loader jar bytes"
    );
    assert_eq!(
        fs::read(
            project.join("libraries/net/fabricmc/intermediary/1.20.1/intermediary-1.20.1.jar")
        )
        .unwrap(),
        b"intermediary jar bytes"
    );
}

#[tokio::test]
async fn fabric_config_keeps_user_jvm_args_on_validated_spawn_path() {
    let dir = LauncherDirGuard::acquire("fabric_args_guard").await;
    let game_root = dir.project_dir("FabGuard");
    let vanilla_config = GameConfig::new(
        PathBuf::from("java"),
        vec!["-Xmx4G".to_string(), "-javaagent:evil.jar".to_string()],
        vec![],
        vec![],
        "net.minecraft.client.main.Main".to_string(),
        game_root,
    );
    let version = VersionMod {
        url: String::new(),
        id: "1.20.1-fabric0.16.9".to_string(),
        main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
        library: Vec::new(),
    };
    let config = fabric_config_case("FabGuard", vanilla_config, &version).await;

    assert!(
        config.jvm_args.contains(&"-javaagent:evil.jar".to_string()),
        "пользовательский аргумент должен пройти через конфиг лоадера: {:?}",
        config.jvm_args
    );
    let error = validate_jvm_args(&config.jvm_args)
        .expect_err("пользовательский debug-аргумент должен быть отклонён");
    assert!(
        error.to_string().contains("-javaagent:evil.jar"),
        "ошибка должна называть аргумент: {error}"
    );
}

#[tokio::test]
async fn fabric_config_filters_shadowed_vanilla_library() {
    let dir = LauncherDirGuard::acquire("fabric_config_filter").await;
    let game_root = dir.project_dir("FabFilter");
    let old_lib = game_root.join("libraries/org/ow2/asm/asm/9.1/asm-9.1.jar");
    fs::create_dir_all(old_lib.parent().unwrap()).unwrap();
    fs::write(&old_lib, b"old").unwrap();
    let new_lib = game_root.join("libraries/org/ow2/asm/asm/9.7/asm-9.7.jar");
    fs::create_dir_all(new_lib.parent().unwrap()).unwrap();
    fs::write(&new_lib, b"new").unwrap();

    let vanilla_config = GameConfig::new(
        PathBuf::from("java"),
        vec![],
        vec![],
        vec![old_lib.to_string_lossy().into_owned()],
        "net.minecraft.client.main.Main".to_string(),
        game_root.clone(),
    );
    let version = VersionMod {
        url: String::new(),
        id: "1.20.1-fabric0.16.9".to_string(),
        main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
        library: vec![LibraryMod {
            name: "org.ow2.asm:asm:9.7".to_string(),
            path: "org/ow2/asm/asm/9.7/asm-9.7.jar".to_string(),
            url: String::new(),
            hash: String::new(),
            size: 1,
        }],
    };
    let config = fabric_config_case("FabFilter", vanilla_config, &version).await;

    assert!(
        config
            .classpath
            .contains(&new_lib.to_string_lossy().into_owned()),
        "новая библиотека лоадера должна остаться: {:?}",
        config.classpath
    );
    assert!(
        !config
            .classpath
            .contains(&old_lib.to_string_lossy().into_owned()),
        "ванильная запись того же артефакта затеняет новую при first-wins и должна отфильтровываться: {:?}",
        config.classpath
    );
}

#[tokio::test]
async fn fabric_versions_reject_unsafe_mc_version() {
    for version in ["../../evil", "/abs", "..\\evil"] {
        let state = ProjectConfig {
            project_name: "FabUnsafe".to_string(),
            mc_version: version.to_string(),
            ..ProjectConfig::default()
        };
        assert!(
            Fabric.versions(&state).await.is_err(),
            "версия игры {version:?} должна отклоняться до запроса и кэша"
        );
    }
}

#[tokio::test]
async fn fabric_latest_version_uses_highest_loader_version() {
    let versions = vec![
        version_mod("0.15.11"),
        version_mod("0.16.9"),
        version_mod("0.16.10"),
    ];

    let latest = Fabric
        .latest_version(&ProjectConfig::default(), &versions)
        .await
        .expect("последняя версия");

    assert_eq!(latest, "0.16.10");
}

#[tokio::test]
async fn fabric_latest_version_errors_when_no_versions() {
    let error = Fabric
        .latest_version(&ProjectConfig::default(), &[])
        .await
        .expect_err("пустой список версий");

    assert!(
        error.to_string().contains("Нет доступных версий Fabric"),
        "ошибка должна сохранять прежний текст: {error}"
    );
}

#[tokio::test]
async fn fabric_version_current_finds_selected_version() {
    let state = loader_project("FabCurrent", "1.20.1", "0.16.9");
    let versions = vec![version_mod("0.16.9"), version_mod("0.17.0")];

    let current = Fabric
        .version_current(&state, &versions)
        .await
        .expect("текущая версия");

    assert_eq!(current.id, "0.16.9");
}

#[tokio::test]
async fn fabric_version_current_errors_when_selected_version_absent() {
    let state = loader_project("FabCurrentMissing", "1.20.1", "0.16.9");
    let versions = vec![version_mod("0.17.0")];

    let error = Fabric
        .version_current(&state, &versions)
        .await
        .expect_err("выбранная версия отсутствует");

    assert!(
        error.to_string().contains("Версия не найдена"),
        "ошибка должна сохранять прежний текст: {error}"
    );
}
