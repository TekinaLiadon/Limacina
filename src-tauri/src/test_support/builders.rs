use std::path::{Path, PathBuf};

use crate::minecraft::structs::GameConfig;
use crate::state::dto::{GlobalState, ProjectConfig, SessionTokens};
use crate::state::launcher_config::LauncherConfig;
use crate::utils::integrity::IntegrityTarget;

use super::guards::LauncherDirGuard;

pub fn loader_project(project: &str, mc_version: &str, loader_version: &str) -> ProjectConfig {
    ProjectConfig {
        project_name: project.to_string(),
        mc_version: mc_version.to_string(),
        loader_version: Some(loader_version.to_string()),
        ..ProjectConfig::default()
    }
}

pub fn vanilla_project(name: &str, mc_version: &str) -> ProjectConfig {
    ProjectConfig {
        project_name: name.to_string(),
        mc_version: mc_version.to_string(),
        ..ProjectConfig::default()
    }
}

pub fn loader_version_mod(id: &str, main_class: &str) -> crate::minecraft::structs::VersionMod {
    crate::minecraft::structs::VersionMod {
        url: String::new(),
        id: id.to_string(),
        main_class: main_class.to_string(),
        library: Vec::new(),
    }
}

pub fn version_mod(id: &str) -> crate::minecraft::structs::VersionMod {
    crate::minecraft::structs::VersionMod {
        url: String::new(),
        id: id.to_string(),
        main_class: String::new(),
        library: Vec::new(),
    }
}

pub fn game_config(
    game_root: &Path,
    jvm_args: Vec<String>,
    game_args: Vec<String>,
    classpath: Vec<String>,
) -> GameConfig {
    GameConfig::new(
        PathBuf::from("java"),
        jvm_args,
        game_args,
        classpath,
        "net.minecraft.client.main.Main".to_string(),
        game_root.to_path_buf(),
    )
}

pub fn loader_vanilla_config(game_root: &Path, client_jar: &str) -> GameConfig {
    game_config(
        game_root,
        vec!["-Xms512M".to_string()],
        vec!["--username".to_string(), "Cordelia".to_string()],
        vec![client_jar.to_string()],
    )
}

pub fn rotation_payload(access: &str, refresh: &str) -> String {
    serde_json::json!({
        "tokens": { "access_token": access, "refresh_token": refresh },
        "profile": { "uuid": "uuid-1", "username": "Steve" }
    })
    .to_string()
}

pub fn offline_global_state(project_name: &str) -> tokio::sync::Mutex<GlobalState> {
    tokio::sync::Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: project_name.to_string(),
            online: false,
            ..ProjectConfig::default()
        },
        session: None,
        launcher_config: Some(LauncherConfig::default()),
        app_version: String::new(),
    })
}

pub fn online_global_state(
    project: &str,
    username: &str,
    server_url: &str,
    with_session: bool,
) -> tokio::sync::Mutex<GlobalState> {
    tokio::sync::Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: project.to_string(),
            online: true,
            server_url: Some(server_url.to_string()),
            ..ProjectConfig::default()
        },
        session: with_session.then(|| SessionTokens {
            access_token: "token-1".to_string(),
            uuid: "uuid-1".to_string(),
            username: username.to_string(),
            project_name: project.to_string(),
        }),
        ..GlobalState::default()
    })
}

pub fn state_with_session(username: &str, project_name: &str) -> tokio::sync::Mutex<GlobalState> {
    tokio::sync::Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: project_name.to_string(),
            online: true,
            ..ProjectConfig::default()
        },
        session: Some(SessionTokens {
            access_token: "access-1".to_string(),
            uuid: "uuid-1".to_string(),
            username: username.to_string(),
            project_name: project_name.to_string(),
        }),
        launcher_config: Some(LauncherConfig::default()),
        app_version: String::new(),
    })
}

pub fn online_state_for_project(project: &ProjectConfig) -> tokio::sync::Mutex<GlobalState> {
    tokio::sync::Mutex::new(GlobalState {
        project_config: project.clone(),
        session: Some(SessionTokens {
            access_token: "token".to_string(),
            uuid: "uuid".to_string(),
            username: "Steve".to_string(),
            project_name: project.project_name.clone(),
        }),
        ..GlobalState::default()
    })
}

pub fn offline_project_config(name: &str) -> ProjectConfig {
    ProjectConfig {
        project_name: name.to_string(),
        mc_version: "1.20.1".to_string(),
        online: false,
        server_url: Some("https://per-project.example.com".to_string()),
        ..ProjectConfig::default()
    }
}

pub async fn seeded_global_state(
    label: &str,
    base: ProjectConfig,
) -> (LauncherDirGuard, tokio::sync::Mutex<GlobalState>) {
    let guard = LauncherDirGuard::acquire(label).await;
    base.save_config()
        .await
        .expect("сохранение базового конфига");
    let state = tokio::sync::Mutex::new(GlobalState {
        project_config: base,
        ..Default::default()
    });
    (guard, state)
}

pub fn integrity_url_target(rel: &str, hash: &str, url: String) -> IntegrityTarget {
    IntegrityTarget::sha1_url(PathBuf::from(rel), hash, url)
}

pub async fn seed_online_project(project_name: &str, server_url: &str) {
    let config = ProjectConfig {
        project_name: project_name.to_string(),
        mc_version: "1.20.1".to_string(),
        server_url: Some(server_url.to_string()),
        online: true,
        ..ProjectConfig::default()
    };
    config
        .save_config()
        .await
        .expect("сохранение конфига проекта");
}

pub async fn seed_offline_project(project_name: &str) {
    let config = ProjectConfig {
        project_name: project_name.to_string(),
        mc_version: "1.20.1".to_string(),
        online: false,
        ..ProjectConfig::default()
    };
    config
        .save_config()
        .await
        .expect("сохранение конфига проекта");
}

pub fn library_mod(name: &str, path: &str) -> crate::minecraft::structs::LibraryMod {
    crate::minecraft::structs::LibraryMod {
        name: name.to_string(),
        path: path.to_string(),
        url: String::new(),
        hash: String::new(),
        size: 1,
    }
}

pub fn cpm_model_entry(id: Option<i64>, file: &str, offline: bool) -> crate::cpm::CpmModelEntry {
    crate::cpm::CpmModelEntry {
        id,
        file: file.to_string(),
        name: file.to_string(),
        url: None,
        skin_type: None,
        offline,
        format: None,
    }
}

pub fn test_launch_config(root: &Path) -> crate::minecraft::structs::LaunchConfig {
    crate::minecraft::structs::LaunchConfig {
        username: "Test".to_string(),
        uuid: "test-uuid".to_string(),
        access_token: "token".to_string(),
        mc_version: "1.18.2".to_string(),
        game_dir: root.to_path_buf(),
        assets_dir: root.join("assets"),
        libraries_dir: root.join("libraries"),
        natives_dir: root.join("natives"),
        jvm_sub_arg: Vec::new(),
    }
}

pub fn launcher_config_body(
    project_name: &str,
    mod_loader: &str,
    loader_version: Option<&str>,
    sync_folders: Option<&[&str]>,
    additive_folders: Option<&[&str]>,
) -> String {
    let mut body = serde_json::json!({
        "projectName": project_name,
        "mcVersion": "1.20.1",
        "modLoader": mod_loader,
        "loaderVersion": loader_version,
        "javaPath": null,
        "jvmArgs": [],
        "minMemory": "-Xms512M",
        "maxMemory": "-Xmx4G",
    });
    if let Some(sync_folders) = sync_folders {
        body["syncFolders"] = serde_json::json!(sync_folders);
    }
    if let Some(additive_folders) = additive_folders {
        body["additiveFolders"] = serde_json::json!(additive_folders);
    }
    body.to_string()
}

fn maven_library(name: &str, path: &str, sha1: &str, size: u64, url: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "downloads": {
            "artifact": {
                "path": path,
                "sha1": sha1,
                "size": size,
                "url": url
            }
        }
    })
}

pub fn logging_library() -> serde_json::Value {
    maven_library(
        "com.mojang:logging:1.0.0",
        "com/mojang/logging/1.0.0/logging-1.0.0.jar",
        "f6ca3b2eee0b80b384e8ed93d368faecb82dfb9b",
        15343,
        "https://libraries.minecraft.net/com/mojang/logging/1.0.0/logging-1.0.0.jar",
    )
}

pub fn jopt_simple_library() -> serde_json::Value {
    maven_library(
        "net.sf.jopt-simple:jopt-simple:5.0.4",
        "net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar",
        "4fdac2fbe92dfad86aa6e9301736f6b4342a3f5c",
        78146,
        "https://libraries.minecraft.net/net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar",
    )
}

pub fn gson_library() -> serde_json::Value {
    maven_library(
        "com.google.code.gson:gson:2.8.9",
        "com/google/code/gson/gson/2.8.9/gson-2.8.9.jar",
        "8a432c1d6825781e21a02db2e2c33c5fde2833b9",
        258075,
        "https://libraries.minecraft.net/com/google/code/gson/gson/2.8.9/gson-2.8.9.jar",
    )
}

pub fn gson_library_no_url() -> serde_json::Value {
    maven_library(
        "com.google.code.gson:gson:2.8.9",
        "com/google/code/gson/gson/2.8.9/gson-2.8.9.jar",
        "8a432c1d6825781e21a02db2e2c33c5fde2833b9",
        258075,
        "",
    )
}
