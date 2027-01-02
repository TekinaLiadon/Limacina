use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::files::{
    check_files, file_size_reason, missing_library_files, project_base, read_loader_manifest,
};
use super::java::check_java;
use super::mods::{check_mod_files, check_mods};
use super::*;
use crate::launcher_server::downloader::{OPTIONAL_MODS_ENDPOINT, SYNC_ENDPOINT};
use crate::minecraft::structs::LibraryMod;
use crate::modrinth::structs::{ManifestEntry, ModrinthManifest};
use crate::state::dto::ModLoader;
use crate::test_support::{
    dir_snapshot, online_state_for_project, sha1_hex, write_test_file, LauncherDirGuard, MockEnv,
};
use crate::utils::env_info::get_current_os;
use mockito::ServerGuard;

fn fake_java(root: &Path) -> String {
    let java = root.join("java/bin/java");
    write_test_file(&java, b"java");
    java.to_string_lossy().into_owned()
}

fn write_version_manifest(
    guard: &LauncherDirGuard,
    mc_version: &str,
    manifest: &serde_json::Value,
) {
    write_test_file(
        &guard
            .root()
            .join("manifest")
            .join(format!("{mc_version}.json")),
        manifest.to_string().as_bytes(),
    );
}

fn vanilla_manifest_json(
    mc_version: &str,
    client_size: u64,
    library_size: u64,
    native_size: u64,
    index_size: u64,
) -> serde_json::Value {
    let os = get_current_os();
    serde_json::json!({
        "id": mc_version,
        "downloads": {
            "client": {
                "sha1": "c".repeat(40),
                "size": client_size,
                "url": "https://example.invalid/client.jar"
            }
        },
        "libraries": [
            {
                "name": "com.example:lib:1.0",
                "downloads": {
                    "artifact": {
                        "path": "com/example/lib/1.0/lib-1.0.jar",
                        "sha1": "a".repeat(40),
                        "size": library_size,
                        "url": "https://example.invalid/lib-1.0.jar"
                    }
                }
            },
            {
                "name": format!("org.lwjgl:lwjgl:3.2.2:natives-{os}"),
                "downloads": {
                    "artifact": {
                        "path": format!("org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-{os}.jar"),
                        "sha1": "b".repeat(40),
                        "size": native_size,
                        "url": "https://example.invalid/natives.jar"
                    }
                }
            }
        ],
        "assetIndex": {
            "id": "1.18",
            "sha1": "d".repeat(40),
            "size": index_size,
            "url": "https://example.invalid/index.json",
            "totalSize": index_size
        },
        "assets": "1.18",
        "mainClass": "net.minecraft.client.main.Main",
        "javaVersion": { "component": "java-runtime-gamma", "majorVersion": 17 }
    })
}

fn seed_vanilla_files(guard: &LauncherDirGuard, mc_version: &str) {
    let base = guard.project_dir("Solo");
    let os = get_current_os();
    write_test_file(&base.join(format!("{mc_version}.jar")), &[0u8; 4]);
    write_test_file(
        &base.join("libraries/com/example/lib/1.0/lib-1.0.jar"),
        &[0u8; 6],
    );
    write_test_file(
        &base.join(format!(
            "libraries/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-{os}.jar"
        )),
        &[0u8; 8],
    );
    write_test_file(&base.join("assets/indexes/1.18.json"), &[0u8; 10]);
}

fn solo_project() -> ProjectConfig {
    ProjectConfig {
        project_name: "Solo".to_string(),
        mc_version: "1.20.1".to_string(),
        ..ProjectConfig::default()
    }
}

#[tokio::test]
async fn java_ready_when_binary_exists_and_manifest_not_cached() {
    let guard = LauncherDirGuard::acquire("readiness_java_ready").await;
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        mc_version: "9.9.9".to_string(),
        ..solo_project()
    };

    let node = check_java(&project).await;

    assert_eq!(node.state, ReadinessState::Ready);
    assert_eq!(node.reason, None);
}

#[tokio::test]
async fn java_not_ready_when_cached_required_major_differs() {
    let guard = LauncherDirGuard::acquire("readiness_java_major").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        java_version: Some(8),
        ..solo_project()
    };

    let node = check_java(&project).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason.as_deref().unwrap_or("").contains("Java 17"),
        "причина называет требуемый мажор: {node:?}"
    );
}

#[tokio::test]
async fn java_not_ready_when_cached_required_major_unknown() {
    let guard = LauncherDirGuard::acquire("readiness_java_major_unknown").await;
    let mut manifest = vanilla_manifest_json("1.20.1", 4, 6, 8, 10);
    manifest["javaVersion"]["majorVersion"] = serde_json::json!(21);
    write_version_manifest(&guard, "1.20.1", &manifest);
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        ..solo_project()
    };

    let node = check_java(&project).await;

    assert_eq!(node.state, ReadinessState::NotReady, "{node:?}");
    assert!(
        node.reason.as_deref().unwrap_or("").contains("Java 21"),
        "причина называет требуемый мажор: {node:?}"
    );
}

#[tokio::test]
async fn java_ready_when_cached_required_major_matches() {
    let guard = LauncherDirGuard::acquire("readiness_java_major_match").await;
    let mut manifest = vanilla_manifest_json("1.20.1", 4, 6, 8, 10);
    manifest["javaVersion"]["majorVersion"] = serde_json::json!(21);
    write_version_manifest(&guard, "1.20.1", &manifest);
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        java_version: Some(21),
        ..solo_project()
    };

    let node = check_java(&project).await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
    assert_eq!(node.reason, None);
}

#[tokio::test]
async fn java_ready_when_cached_manifest_has_no_java_requirement() {
    let guard = LauncherDirGuard::acquire("readiness_java_no_requirement").await;
    let mut manifest = vanilla_manifest_json("1.20.1", 4, 6, 8, 10);
    manifest
        .as_object_mut()
        .expect("манифест-объект")
        .remove("javaVersion");
    write_version_manifest(&guard, "1.20.1", &manifest);
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        ..solo_project()
    };

    let node = check_java(&project).await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
    assert_eq!(node.reason, None);
}

#[tokio::test]
async fn java_not_ready_when_cached_required_major_differs_at_21() {
    let guard = LauncherDirGuard::acquire("readiness_java_major_differs_21").await;
    let mut manifest = vanilla_manifest_json("1.20.1", 4, 6, 8, 10);
    manifest["javaVersion"]["majorVersion"] = serde_json::json!(21);
    write_version_manifest(&guard, "1.20.1", &manifest);
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        java_version: Some(8),
        ..solo_project()
    };

    let node = check_java(&project).await;

    assert_eq!(node.state, ReadinessState::NotReady, "{node:?}");
    assert!(
        node.reason.as_deref().unwrap_or("").contains("Java 21"),
        "причина называет требуемый мажор: {node:?}"
    );
}

#[tokio::test]
async fn java_error_when_manifest_cache_is_broken() {
    let guard = LauncherDirGuard::acquire("readiness_java_broken_cache").await;
    write_test_file(
        &guard.root().join("manifest").join("1.20.1.json"),
        b"not json",
    );
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        ..solo_project()
    };

    let node = check_java(&project).await;

    assert_eq!(node.state, ReadinessState::Error);
    assert!(
        node.reason.as_deref().unwrap_or("").contains("манифест"),
        "причина называет манифест: {node:?}"
    );
}

#[tokio::test]
async fn java_not_ready_when_executable_missing() {
    let guard = LauncherDirGuard::acquire("readiness_java_missing").await;
    let project = ProjectConfig {
        java_path: Some(
            guard
                .root()
                .join("java/bin/java")
                .to_string_lossy()
                .into_owned(),
        ),
        ..solo_project()
    };

    let node = check_java(&project).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(node.reason.as_deref().unwrap_or("").contains("Java"));
}

#[tokio::test]
async fn files_not_ready_without_version_manifest_cache() {
    let _guard = LauncherDirGuard::acquire("readiness_files_no_cache").await;

    let node = check_files(&solo_project()).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert_eq!(node.reason.as_deref(), Some("Файлы не установлены"));
}

#[tokio::test]
async fn files_ready_when_targets_exist_with_matching_sizes() {
    let guard = LauncherDirGuard::acquire("readiness_files_ready").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");

    let node = check_files(&solo_project()).await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
}

#[tokio::test]
async fn files_not_ready_when_target_missing() {
    let guard = LauncherDirGuard::acquire("readiness_files_missing").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    std::fs::remove_file(
        guard
            .project_dir("Solo")
            .join("libraries/com/example/lib/1.0/lib-1.0.jar"),
    )
    .expect("удаление библиотеки");

    let node = check_files(&solo_project()).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason.as_deref().unwrap_or("").contains("lib-1.0.jar"),
        "причина называет файл: {node:?}"
    );
}

#[tokio::test]
async fn files_not_ready_when_target_size_differs() {
    let guard = LauncherDirGuard::acquire("readiness_files_size").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_test_file(
        &guard
            .project_dir("Solo")
            .join("libraries/com/example/lib/1.0/lib-1.0.jar"),
        &[0u8; 5],
    );

    let node = check_files(&solo_project()).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason
            .as_deref()
            .unwrap_or("")
            .contains("Размер файла не совпадает"),
        "причина называет размер: {node:?}"
    );
}

fn forge_project(loader_version: &str) -> ProjectConfig {
    ProjectConfig {
        mod_loader: ModLoader::Forge,
        loader_version: Some(loader_version.to_string()),
        ..solo_project()
    }
}

fn forge_loader_manifest_json() -> serde_json::Value {
    forge_loader_manifest_with_size(12)
}

fn forge_loader_manifest_with_size(size: i64) -> serde_json::Value {
    crate::test_support::loader_manifest_json(
        "47.2.0",
        "cpw.mods.bootstraplauncher.BootstrapLauncher",
        serde_json::json!([
            {
                "name": "net.minecraftforge:forge:1.20.1-47.2.0:universal",
                "downloads": {
                    "artifact": {
                        "path": "net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-universal.jar",
                        "sha1": "e".repeat(40),
                        "size": size,
                        "url": ""
                    }
                }
            }
        ]),
    )
}

fn write_loader_manifest(
    guard: &LauncherDirGuard,
    prefix: &str,
    version: &str,
    manifest: &serde_json::Value,
) -> PathBuf {
    let path = guard
        .root()
        .join("manifest")
        .join(format!("{prefix}_{version}.json"));
    write_test_file(&path, manifest.to_string().as_bytes());
    path
}

#[tokio::test]
async fn files_ready_with_loader_jar_and_libraries() {
    let guard = LauncherDirGuard::acquire("readiness_files_loader_ready").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_loader_manifest(&guard, "forge", "47.2.0", &forge_loader_manifest_json());
    let base = guard.project_dir("Solo");
    write_test_file(&base.join("1.20.1-47.2.0.jar"), b"loader");
    write_test_file(
        &base.join(
            "libraries/net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-universal.jar",
        ),
        &[0u8; 12],
    );

    let node = check_files(&forge_project("47.2.0")).await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
}

#[tokio::test]
async fn files_not_ready_without_loader_jar() {
    let guard = LauncherDirGuard::acquire("readiness_files_loader_jar").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_loader_manifest(&guard, "forge", "47.2.0", &forge_loader_manifest_json());

    let node = check_files(&forge_project("47.2.0")).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason
            .as_deref()
            .unwrap_or("")
            .contains("1.20.1-47.2.0.jar"),
        "причина называет jar загрузчика: {node:?}"
    );
}

#[tokio::test]
async fn files_not_ready_without_loader_library() {
    let guard = LauncherDirGuard::acquire("readiness_files_loader_lib").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_loader_manifest(&guard, "forge", "47.2.0", &forge_loader_manifest_json());
    write_test_file(
        &guard.project_dir("Solo").join("1.20.1-47.2.0.jar"),
        b"loader",
    );

    let node = check_files(&forge_project("47.2.0")).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason
            .as_deref()
            .unwrap_or("")
            .contains("forge-1.20.1-47.2.0-universal.jar"),
        "причина называет библиотеку загрузчика: {node:?}"
    );
}

#[tokio::test]
async fn files_not_ready_when_loader_library_size_differs() {
    let guard = LauncherDirGuard::acquire("readiness_files_loader_lib_size").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_loader_manifest(&guard, "forge", "47.2.0", &forge_loader_manifest_json());
    let base = guard.project_dir("Solo");
    write_test_file(&base.join("1.20.1-47.2.0.jar"), b"loader");
    write_test_file(
        &base.join(
            "libraries/net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-universal.jar",
        ),
        &[0u8; 5],
    );

    let node = check_files(&forge_project("47.2.0")).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert_eq!(
        node.reason.as_deref(),
        Some(
            "Размер файла не совпадает: net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-universal.jar (ожидалось 12 байт, найдено 5)"
        ),
        "{node:?}"
    );
}

#[tokio::test]
async fn files_ready_when_loader_library_size_is_unknown() {
    let guard = LauncherDirGuard::acquire("readiness_files_loader_lib_unknown").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_loader_manifest(
        &guard,
        "forge",
        "47.2.0",
        &forge_loader_manifest_with_size(0),
    );
    let base = guard.project_dir("Solo");
    write_test_file(&base.join("1.20.1-47.2.0.jar"), b"loader");
    write_test_file(
        &base.join(
            "libraries/net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-universal.jar",
        ),
        &[0u8; 5],
    );

    let node = check_files(&forge_project("47.2.0")).await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
}

fn fabric_loader_manifest_json() -> serde_json::Value {
    fabric_loader_manifest_with_size(8)
}

fn fabric_loader_manifest_with_size(size: i64) -> serde_json::Value {
    serde_json::json!([crate::test_support::fabric_manifest_json(
        serde_json::json!("net.fabricmc.loader.impl.launch.knot.KnotClient"),
        serde_json::json!([
            {"name": "org.ow2.asm:asm:9.6", "url": null, "sha1": "a", "size": size}
        ]),
    )])
}

fn fabric_project(loader_version: &str) -> ProjectConfig {
    ProjectConfig {
        mod_loader: ModLoader::Fabric,
        loader_version: Some(loader_version.to_string()),
        ..solo_project()
    }
}

#[tokio::test]
async fn fabric_files_ready_with_loader_jar_and_libraries() {
    let guard = LauncherDirGuard::acquire("readiness_fabric_ready").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_test_file(
        &guard.root().join("manifest").join("fabric_1.20.1.json"),
        fabric_loader_manifest_json().to_string().as_bytes(),
    );
    let base = guard.project_dir("Solo");
    write_test_file(&base.join("0.16.9.jar"), b"loader");
    write_test_file(
        &base.join("libraries/org/ow2/asm/asm/9.6/asm-9.6.jar"),
        &[0u8; 8],
    );
    write_test_file(
        &base.join("libraries/net/fabricmc/intermediary/1.20.1/intermediary-1.20.1.jar"),
        b"intermediary",
    );

    let node = check_files(&fabric_project("0.16.9")).await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
}

#[tokio::test]
async fn fabric_files_not_ready_without_loader_library() {
    let guard = LauncherDirGuard::acquire("readiness_fabric_library").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_test_file(
        &guard.root().join("manifest").join("fabric_1.20.1.json"),
        fabric_loader_manifest_json().to_string().as_bytes(),
    );
    let base = guard.project_dir("Solo");
    write_test_file(&base.join("0.16.9.jar"), b"loader");
    write_test_file(
        &base.join("libraries/net/fabricmc/intermediary/1.20.1/intermediary-1.20.1.jar"),
        b"intermediary",
    );

    let node = check_files(&fabric_project("0.16.9")).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason.as_deref().unwrap_or("").contains("asm-9.6.jar"),
        "причина называет библиотеку Fabric: {node:?}"
    );
}

#[tokio::test]
async fn fabric_files_not_ready_when_loader_library_size_differs() {
    let guard = LauncherDirGuard::acquire("readiness_fabric_library_size").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_test_file(
        &guard.root().join("manifest").join("fabric_1.20.1.json"),
        fabric_loader_manifest_json().to_string().as_bytes(),
    );
    let base = guard.project_dir("Solo");
    write_test_file(&base.join("0.16.9.jar"), b"loader");
    write_test_file(
        &base.join("libraries/org/ow2/asm/asm/9.6/asm-9.6.jar"),
        &[0u8; 4],
    );
    write_test_file(
        &base.join("libraries/net/fabricmc/intermediary/1.20.1/intermediary-1.20.1.jar"),
        b"intermediary",
    );

    let node = check_files(&fabric_project("0.16.9")).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert_eq!(
        node.reason.as_deref(),
        Some("Размер файла не совпадает: org/ow2/asm/asm/9.6/asm-9.6.jar (ожидалось 8 байт, найдено 4)")
    );
}

#[tokio::test]
async fn fabric_files_ready_when_library_size_is_unknown_marker() {
    let guard = LauncherDirGuard::acquire("readiness_fabric_library_unknown").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    write_test_file(
        &guard.root().join("manifest").join("fabric_1.20.1.json"),
        fabric_loader_manifest_with_size(1).to_string().as_bytes(),
    );
    let base = guard.project_dir("Solo");
    write_test_file(&base.join("0.16.9.jar"), b"loader");
    write_test_file(
        &base.join("libraries/org/ow2/asm/asm/9.6/asm-9.6.jar"),
        &[0u8; 4],
    );
    write_test_file(
        &base.join("libraries/net/fabricmc/intermediary/1.20.1/intermediary-1.20.1.jar"),
        b"intermediary",
    );

    let node = check_files(&fabric_project("0.16.9")).await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
}

#[tokio::test]
async fn fabric_files_not_ready_without_loader_cache() {
    let guard = LauncherDirGuard::acquire("readiness_fabric_cache").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");

    let node = check_files(&fabric_project("0.16.9")).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason
            .as_deref()
            .unwrap_or("")
            .contains("Манифест загрузчика не найден"),
        "причина называет кэш Fabric: {node:?}"
    );
}

#[tokio::test]
async fn broken_loader_manifest_is_kept_and_reported() {
    let guard = LauncherDirGuard::acquire("readiness_files_loader_broken").await;
    write_version_manifest(
        &guard,
        "1.20.1",
        &vanilla_manifest_json("1.20.1", 4, 6, 8, 10),
    );
    seed_vanilla_files(&guard, "1.20.1");
    let path = write_loader_manifest(
        &guard,
        "forge",
        "47.2.0",
        &serde_json::json!({ "libraries": "not a manifest" }),
    );

    let node = check_files(&forge_project("47.2.0")).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason.as_deref().unwrap_or("").contains("повреждён"),
        "причина называет повреждённый манифест: {node:?}"
    );
    assert!(
        path.exists(),
        "битый манифест загрузчика не должен удаляться проверкой"
    );
}

#[tokio::test]
async fn read_loader_manifest_reports_missing_file_and_keeps_path() {
    let guard = LauncherDirGuard::acquire("readiness_manifest_missing").await;
    let path = guard.root().join("manifest").join("forge_47.2.0.json");

    let outcome = read_loader_manifest::<serde_json::Value>(&path)
        .await
        .expect("отсутствие файла не ошибка чтения");
    let reason = outcome.expect_err("отсутствие файла даёт причину");

    assert_eq!(
        reason,
        format!("Манифест загрузчика не найден: {}", path.display())
    );
}

#[tokio::test]
async fn read_loader_manifest_reports_broken_json_without_deleting_file() {
    let guard = LauncherDirGuard::acquire("readiness_manifest_broken").await;
    let path = guard.root().join("manifest").join("fabric_1.20.1.json");
    write_test_file(&path, b"[not json");

    let outcome = read_loader_manifest::<Vec<serde_json::Value>>(&path)
        .await
        .expect("битый json не ошибка чтения");
    let reason = outcome.expect_err("битый json даёт причину");

    assert!(
        reason.starts_with(&format!(
            "Манифест загрузчика повреждён: {} (",
            path.display()
        )),
        "{reason}"
    );
    assert!(path.exists(), "битый манифест остаётся на диске");
}

#[tokio::test]
async fn read_loader_manifest_parses_valid_manifest() {
    let guard = LauncherDirGuard::acquire("readiness_manifest_valid").await;
    let path = guard.root().join("manifest").join("forge_47.2.0.json");
    write_test_file(&path, br#"{"id":"forge"}"#);

    let manifest = read_loader_manifest::<serde_json::Value>(&path)
        .await
        .expect("чтение без ошибок")
        .expect("валидный json разбирается");

    assert_eq!(manifest["id"], "forge");
}

#[tokio::test]
async fn read_loader_manifest_propagates_read_error_with_context() {
    let guard = LauncherDirGuard::acquire("readiness_manifest_read_error").await;
    let path = guard.root().join("manifest");
    std::fs::create_dir_all(&path).expect("каталог манифестов");

    let error = read_loader_manifest::<serde_json::Value>(&path)
        .await
        .expect_err("каталог вместо файла — ошибка чтения");

    assert!(
        error
            .to_string()
            .starts_with("Не удалось прочитать манифест загрузчика"),
        "{error:#}"
    );
}

#[tokio::test]
async fn file_size_reason_reports_missing_and_mismatched_sizes() {
    let guard = LauncherDirGuard::acquire("readiness_file_size").await;
    let base = guard.project_dir("Solo");
    let rel_path = Path::new("libraries/check.jar");

    let missing = file_size_reason(&base, rel_path, Some(10))
        .await
        .expect("отсутствие файла не ошибка чтения");
    assert_eq!(
        missing.as_deref(),
        Some("Отсутствует файл: libraries/check.jar")
    );

    write_test_file(&base.join(rel_path), &[0u8; 4]);
    let mismatched = file_size_reason(&base, rel_path, Some(10))
        .await
        .expect("несовпадение размера не ошибка чтения");
    assert_eq!(
        mismatched.as_deref(),
        Some("Размер файла не совпадает: libraries/check.jar (ожидалось 10 байт, найдено 4)")
    );

    let matched = file_size_reason(&base, rel_path, Some(4))
        .await
        .expect("совпадение размера не ошибка чтения");
    assert_eq!(matched, None);

    let unchecked = file_size_reason(&base, rel_path, None)
        .await
        .expect("без ожидаемого размера ошибки чтения нет");
    assert_eq!(unchecked, None);
}

#[tokio::test]
async fn file_size_reason_propagates_read_error_with_context() {
    let guard = LauncherDirGuard::acquire("readiness_file_size_error").await;
    let blocker = guard.root().join("blocker");
    write_test_file(&blocker, b"file");
    let rel_path = Path::new("libraries/check.jar");

    let error = file_size_reason(&blocker, rel_path, None)
        .await
        .expect_err("родитель-файл вместо папки не даёт метаданных");

    assert_eq!(
        error.to_string(),
        "Не удалось прочитать файл libraries/check.jar"
    );
}

fn library_with_path(path: &str, size: i64) -> LibraryMod {
    LibraryMod {
        name: "com.example:check:1.0".to_string(),
        path: path.to_string(),
        url: String::new(),
        hash: String::new(),
        size,
    }
}

#[tokio::test]
async fn missing_library_files_respects_size_known_predicate() {
    let guard = LauncherDirGuard::acquire("readiness_library_predicate").await;
    let base = guard.project_dir("Solo");
    write_test_file(&base.join("libraries/com/example/check-1.0.jar"), &[0u8; 5]);
    let library = library_with_path("com/example/check-1.0.jar", 1);

    let fabric = missing_library_files(&base, std::slice::from_ref(&library), |size| size > 1)
        .await
        .expect("проверка без ожидаемого размера не ошибается");
    assert_eq!(fabric, None);

    let installer = missing_library_files(&base, std::slice::from_ref(&library), |size| size > 0)
        .await
        .expect("проверка размера не ошибается");
    assert_eq!(
        installer.as_deref(),
        Some("Размер файла не совпадает: com/example/check-1.0.jar (ожидалось 1 байт, найдено 5)")
    );
}

#[tokio::test]
async fn missing_library_files_reports_missing_and_matching_libraries() {
    let guard = LauncherDirGuard::acquire("readiness_library_missing").await;
    let base = guard.project_dir("Solo");
    let missing = library_with_path("com/example/gone-1.0.jar", 8);

    let reason = missing_library_files(&base, &[missing], |size| size > 0)
        .await
        .expect("отсутствие библиотеки не ошибка чтения");
    assert_eq!(
        reason.as_deref(),
        Some("Отсутствует файл: com/example/gone-1.0.jar")
    );

    write_test_file(&base.join("libraries/com/example/gone-1.0.jar"), &[0u8; 8]);
    let ready = missing_library_files(
        &base,
        &[library_with_path("com/example/gone-1.0.jar", 8)],
        |size| size > 0,
    )
    .await
    .expect("проверка существующей библиотеки не ошибается");
    assert_eq!(ready, None);

    let unknown = missing_library_files(
        &base,
        &[library_with_path("com/example/gone-1.0.jar", 0)],
        |size| size > 0,
    )
    .await
    .expect("неизвестный размер не ошибка чтения");
    assert_eq!(unknown, None);
}

#[tokio::test]
async fn missing_library_files_propagates_invalid_library_path() {
    let guard = LauncherDirGuard::acquire("readiness_library_invalid_path").await;
    let base = guard.project_dir("Solo");
    let library = library_with_path("../escape.jar", 8);

    let error = missing_library_files(&base, &[library], |size| size > 0)
        .await
        .expect_err("небезопасный путь библиотеки — ошибка");

    assert!(
        error
            .to_string()
            .contains("Недопустимый путь библиотеки из манифеста"),
        "{error:#}"
    );
}

#[tokio::test]
async fn project_base_resolves_project_folder() {
    let guard = LauncherDirGuard::acquire("readiness_project_base").await;

    let base = project_base(&solo_project()).expect("папка проекта определяется");

    assert_eq!(base, guard.project_dir("Solo"));
}

fn online_project(name: &str, server_url: &str, optional_mods: Vec<String>) -> ProjectConfig {
    ProjectConfig {
        project_name: name.to_string(),
        mc_version: "1.20.1".to_string(),
        online: true,
        server_url: Some(server_url.to_string()),
        optional_mods,
        ..ProjectConfig::default()
    }
}

fn list_body(entries: &[(&str, &str)]) -> String {
    let map: HashMap<&str, &str> = entries.iter().copied().collect();
    serde_json::to_string(&map).expect("сериализация списка")
}

async fn mock_list(server: &mut ServerGuard, path: &str, body: &str) {
    server
        .mock("GET", path)
        .with_status(200)
        .with_body(body)
        .create_async()
        .await;
}

#[tokio::test]
async fn online_mods_ready_with_matching_hashes_and_selected_optional() {
    let MockEnv {
        dir: guard,
        mut server,
    } = MockEnv::acquire("readiness_mods_ready").await;
    let core = sha1_hex(b"core");
    let extra = sha1_hex(b"extra");
    let server_config = sha1_hex(b"server config");
    mock_list(
        &mut server,
        SYNC_ENDPOINT,
        &list_body(&[
            ("mods/core.jar", &core),
            ("configs/server.json", &server_config),
        ]),
    )
    .await;
    let legacy = server
        .mock("GET", "/v1/launcher/files/mods")
        .expect(0)
        .with_status(200)
        .with_body("{}")
        .create_async()
        .await;
    mock_list(
        &mut server,
        OPTIONAL_MODS_ENDPOINT,
        &list_body(&[
            ("optional-mods/extra.jar", &extra),
            ("optional-mods/skip.jar", &sha1_hex(b"skip")),
        ]),
    )
    .await;
    let project = online_project(
        "Solo",
        &server.url(),
        vec!["optional-mods/extra.jar".to_string()],
    );
    let state = online_state_for_project(&project);
    let mods_dir = guard.project_dir("Solo").join("mods");
    write_test_file(&mods_dir.join("core.jar"), b"core");
    write_test_file(&mods_dir.join("extra.jar"), b"extra");

    let node = check_mods(&project, &state).await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
    assert!(
        !mods_dir.join("skip.jar").exists(),
        "невыбранный необязательный мод не требуется и не скачивается"
    );
    legacy.assert_async().await;
}

#[tokio::test]
async fn online_mods_not_ready_on_foreign_hash_without_touching_files() {
    let MockEnv {
        dir: guard,
        mut server,
    } = MockEnv::acquire("readiness_mods_hash").await;
    mock_list(
        &mut server,
        SYNC_ENDPOINT,
        &list_body(&[("mods/core.jar", &sha1_hex(b"core"))]),
    )
    .await;
    mock_list(&mut server, OPTIONAL_MODS_ENDPOINT, &list_body(&[])).await;
    let project = online_project("Solo", &server.url(), vec![]);
    let state = online_state_for_project(&project);
    let mod_path = guard.project_dir("Solo").join("mods/core.jar");
    write_test_file(&mod_path, b"corrupted");

    let node = check_mods(&project, &state).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(
        node.reason.as_deref().unwrap_or("").contains("core.jar"),
        "причина называет мод: {node:?}"
    );
    assert_eq!(
        std::fs::read(&mod_path).expect("мод на месте"),
        b"corrupted",
        "проверка не скачивает и не ремонтирует моды"
    );
}

#[tokio::test]
async fn online_mods_not_ready_when_mandatory_mod_missing() {
    let MockEnv {
        dir: guard,
        mut server,
    } = MockEnv::acquire("readiness_mods_missing").await;
    mock_list(
        &mut server,
        SYNC_ENDPOINT,
        &list_body(&[("mods/core.jar", &sha1_hex(b"core"))]),
    )
    .await;
    mock_list(&mut server, OPTIONAL_MODS_ENDPOINT, &list_body(&[])).await;
    let project = online_project("Solo", &server.url(), vec![]);
    let state = online_state_for_project(&project);

    let node = check_mods(&project, &state).await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(node.reason.as_deref().unwrap_or("").contains("core.jar"));
    assert!(
        !guard.project_dir("Solo").join("mods/core.jar").exists(),
        "отсутствующий мод не скачивается"
    );
}

#[tokio::test]
async fn online_mods_server_error_keeps_other_nodes() {
    let MockEnv {
        dir: guard,
        mut server,
    } = MockEnv::acquire("readiness_mods_500").await;
    server
        .mock("GET", SYNC_ENDPOINT)
        .with_status(500)
        .with_body("boom")
        .create_async()
        .await;
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        mc_version: "9.9.9".to_string(),
        ..online_project("Solo", &server.url(), vec![])
    };
    let state = online_state_for_project(&project);

    let readiness = gather_readiness(&project, &state).await;

    assert_eq!(readiness.mods.state, ReadinessState::Error);
    assert!(
        readiness
            .mods
            .reason
            .as_deref()
            .unwrap_or("")
            .contains("500"),
        "причина называет статус: {:?}",
        readiness.mods
    );
    assert_eq!(
        readiness.java.state,
        ReadinessState::Ready,
        "ошибка модов не отменяет узел Java"
    );
    assert_eq!(
        readiness.files.state,
        ReadinessState::NotReady,
        "ошибка модов не отменяет узел файлов"
    );
}

#[tokio::test]
async fn online_mods_timeout_reports_error_and_keeps_other_nodes() {
    let MockEnv {
        dir: guard,
        mut server,
    } = MockEnv::acquire("readiness_mods_timeout").await;
    server
        .mock("GET", SYNC_ENDPOINT)
        .with_chunked_body(|writer| {
            writer.write_all(b"partial")?;
            std::thread::sleep(Duration::from_secs(6));
            Ok(())
        })
        .create_async()
        .await;
    let project = ProjectConfig {
        java_path: Some(fake_java(guard.root())),
        mc_version: "9.9.9".to_string(),
        ..online_project("Solo", &server.url(), vec![])
    };
    let state = online_state_for_project(&project);

    let readiness = gather_readiness(&project, &state).await;

    assert_eq!(readiness.mods.state, ReadinessState::Error);
    assert_eq!(
        readiness.mods.reason.as_deref(),
        Some("Сервер не ответил за 5 секунд")
    );
    assert_eq!(
        readiness.java.state,
        ReadinessState::Ready,
        "таймаут модов не отменяет узел Java"
    );
    assert_eq!(
        readiness.files.state,
        ReadinessState::NotReady,
        "таймаут модов не отменяет узел файлов"
    );
}

fn write_modrinth_manifest(base: &Path, entries: &[(&str, &[u8])]) {
    let mods: HashMap<String, ManifestEntry> = entries
        .iter()
        .enumerate()
        .map(|(index, (filename, bytes))| {
            (
                format!("project-{index}"),
                ManifestEntry {
                    project_id: format!("project-{index}"),
                    slug: None,
                    title: (*filename).to_string(),
                    icon_url: None,
                    filename: (*filename).to_string(),
                    sha1: sha1_hex(bytes),
                    version_id: format!("version-{index}"),
                    version_number: "1".to_string(),
                },
            )
        })
        .collect();
    let manifest = ModrinthManifest {
        mods,
        known_hashes: Vec::new(),
    };
    write_test_file(
        &base.join("modrinth.json"),
        serde_json::to_string(&manifest)
            .expect("сериализация modrinth.json")
            .as_bytes(),
    );
}

fn offline_loader_project() -> ProjectConfig {
    ProjectConfig {
        online: false,
        mod_loader: ModLoader::Forge,
        loader_version: Some("47.2.0".to_string()),
        ..solo_project()
    }
}

#[tokio::test]
async fn offline_loader_mods_ready_when_modrinth_entries_match() {
    let guard = LauncherDirGuard::acquire("readiness_offline_mods_ready").await;
    let base = guard.project_dir("Solo");
    write_modrinth_manifest(&base, &[("recorded.jar", b"recorded")]);
    write_test_file(&base.join("mods/recorded.jar"), b"recorded");

    let node = check_mods(
        &offline_loader_project(),
        &Mutex::new(GlobalState::default()),
    )
    .await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
}

#[tokio::test]
async fn offline_loader_mods_not_ready_when_modrinth_entry_missing() {
    let guard = LauncherDirGuard::acquire("readiness_offline_mods_missing").await;
    let base = guard.project_dir("Solo");
    write_modrinth_manifest(&base, &[("recorded.jar", b"recorded")]);

    let node = check_mods(
        &offline_loader_project(),
        &Mutex::new(GlobalState::default()),
    )
    .await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert!(node
        .reason
        .as_deref()
        .unwrap_or("")
        .contains("recorded.jar"));
}

#[tokio::test]
async fn offline_loader_mods_not_ready_when_modrinth_hash_differs() {
    let guard = LauncherDirGuard::acquire("readiness_offline_mods_hash").await;
    let base = guard.project_dir("Solo");
    write_modrinth_manifest(&base, &[("recorded.jar", b"recorded")]);
    write_test_file(&base.join("mods/recorded.jar"), b"other");

    let node = check_mods(
        &offline_loader_project(),
        &Mutex::new(GlobalState::default()),
    )
    .await;

    assert_eq!(node.state, ReadinessState::NotReady);
    assert_eq!(
        std::fs::read(base.join("mods/recorded.jar")).expect("мод на месте"),
        b"other",
        "проверка не перезаписывает моды"
    );
}

#[tokio::test]
async fn offline_vanilla_mods_not_needed_without_network() {
    let _guard = LauncherDirGuard::acquire("readiness_offline_vanilla").await;
    let project = ProjectConfig {
        online: false,
        ..solo_project()
    };

    let node = check_mods(&project, &Mutex::new(GlobalState::default())).await;

    assert_eq!(node.state, ReadinessState::NotNeeded);
    assert_eq!(node.reason, None);
}

#[tokio::test]
async fn offline_loader_mods_reject_unsafe_modrinth_filename() {
    let guard = LauncherDirGuard::acquire("readiness_offline_mods_unsafe").await;
    let base = guard.project_dir("Solo");
    write_modrinth_manifest(&base, &[("../escape.jar", b"recorded")]);

    let node = check_mods(
        &offline_loader_project(),
        &Mutex::new(GlobalState::default()),
    )
    .await;

    assert_eq!(node.state, ReadinessState::Error);
    assert_eq!(
        node.reason.as_deref(),
        Some("Недопустимое имя файла мода: ../escape.jar")
    );
}

#[tokio::test]
async fn check_mod_files_ready_without_expected_mods() {
    let guard = LauncherDirGuard::acquire("readiness_mod_files_empty").await;

    let node = check_mod_files(&guard.project_dir("Solo").join("mods"), Vec::new()).await;

    assert_eq!(node.state, ReadinessState::Ready);
    assert_eq!(node.reason, None);
}

#[tokio::test]
async fn check_mod_files_accepts_uppercase_expected_hash() {
    let guard = LauncherDirGuard::acquire("readiness_mod_files_case").await;
    let mods_dir = guard.project_dir("Solo").join("mods");
    write_test_file(&mods_dir.join("recorded.jar"), b"recorded");

    let node = check_mod_files(
        &mods_dir,
        vec![(
            "recorded.jar".to_string(),
            sha1_hex(b"recorded").to_uppercase(),
        )],
    )
    .await;

    assert_eq!(node.state, ReadinessState::Ready, "{node:?}");
}

#[tokio::test]
async fn check_mod_files_reports_missing_mod_and_read_error() {
    let guard = LauncherDirGuard::acquire("readiness_mod_files_errors").await;
    let mods_dir = guard.project_dir("Solo").join("mods");
    let hash = "a".repeat(40);

    let missing = check_mod_files(&mods_dir, vec![("absent.jar".to_string(), hash.clone())]).await;
    assert_eq!(missing.state, ReadinessState::NotReady);
    assert_eq!(
        missing.reason.as_deref(),
        Some("Мод не установлен: absent.jar")
    );

    std::fs::create_dir_all(mods_dir.join("unreadable.jar")).expect("каталог с именем мода");
    let unreadable = check_mod_files(&mods_dir, vec![("unreadable.jar".to_string(), hash)]).await;
    assert_eq!(unreadable.state, ReadinessState::Error);
    assert!(
        unreadable
            .reason
            .as_deref()
            .unwrap_or("")
            .starts_with("Не удалось прочитать мод unreadable.jar: "),
        "{unreadable:?}"
    );
}

#[tokio::test]
async fn first_run_reports_files_not_ready_and_keeps_other_nodes() {
    let guard = LauncherDirGuard::acquire("readiness_first_run").await;
    let project = ProjectConfig {
        online: false,
        java_path: Some(fake_java(guard.root())),
        ..solo_project()
    };
    let state = Mutex::new(GlobalState {
        project_config: project.clone(),
        ..GlobalState::default()
    });

    let readiness = gather_readiness(&project, &state).await;

    assert_eq!(readiness.project, "Solo");
    assert_eq!(readiness.files.state, ReadinessState::NotReady);
    assert_eq!(
        readiness.files.reason.as_deref(),
        Some("Файлы не установлены")
    );
    assert_eq!(readiness.java.state, ReadinessState::Ready);
    assert_eq!(readiness.mods.state, ReadinessState::NotNeeded);
}

fn node_for(state: ReadinessState) -> ReadinessNode {
    let reason = match state {
        ReadinessState::Ready | ReadinessState::NotNeeded => None,
        ReadinessState::NotReady | ReadinessState::Error => Some(format!("причина {state:?}")),
    };
    ReadinessNode { state, reason }
}

#[test]
fn assembling_enumerates_all_64_combinations_without_losing_a_node() {
    let states = [
        ReadinessState::Ready,
        ReadinessState::NotReady,
        ReadinessState::Error,
        ReadinessState::NotNeeded,
    ];
    let mut total = 0;
    for java in states {
        for files in states {
            for mods in states {
                let java_node = node_for(java);
                let files_node = node_for(files);
                let mods_node = node_for(mods);

                let readiness = assemble_readiness(
                    "Proj",
                    java_node.clone(),
                    files_node.clone(),
                    mods_node.clone(),
                );

                assert_eq!(readiness.project, "Proj");
                assert_eq!(readiness.java, java_node, "узел Java теряется или меняется");
                assert_eq!(
                    readiness.files, files_node,
                    "узел файлов теряется или меняется"
                );
                assert_eq!(
                    readiness.mods, mods_node,
                    "узел модов теряется или меняется"
                );
                total += 1;
            }
        }
    }
    assert_eq!(total, 64);
}

#[tokio::test]
async fn readiness_calls_never_change_launcher_tree() {
    let MockEnv {
        dir: guard,
        mut server,
    } = MockEnv::acquire("readiness_no_writes").await;
    let java = fake_java(guard.root());

    let vanilla = ProjectConfig {
        project_name: "Vanilla".to_string(),
        online: false,
        java_path: Some(java.clone()),
        ..solo_project()
    };

    let forge_base = guard.project_dir("Forge");
    write_test_file(&forge_base.join("mods/recorded.jar"), b"recorded");
    write_modrinth_manifest(&forge_base, &[("recorded.jar", b"recorded")]);
    let forge = ProjectConfig {
        project_name: "Forge".to_string(),
        java_path: Some(java),
        ..offline_loader_project()
    };

    let online = online_project("Online", &server.url(), vec![]);
    mock_list(&mut server, SYNC_ENDPOINT, "{}").await;
    mock_list(&mut server, OPTIONAL_MODS_ENDPOINT, "{}").await;

    let cases = vec![
        (
            vanilla.clone(),
            Mutex::new(GlobalState {
                project_config: vanilla,
                ..GlobalState::default()
            }),
        ),
        (
            forge.clone(),
            Mutex::new(GlobalState {
                project_config: forge,
                ..GlobalState::default()
            }),
        ),
        (online.clone(), online_state_for_project(&online)),
    ];

    for (project, state) in cases {
        let before = dir_snapshot(guard.root());
        let _ = gather_readiness(&project, &state).await;
        let after = dir_snapshot(guard.root());
        assert_eq!(
            before, after,
            "проверка готовности не должна менять каталоги проекта {}",
            project.project_name
        );
    }
}
