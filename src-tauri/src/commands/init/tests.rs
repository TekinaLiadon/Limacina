use super::initialize_project_inner;
use crate::state::config::{load_config, seed_broken_project_config};
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::test_support::{
    launcher_config_body, mock_get, offline_project_config, LauncherDirGuard, MockEnv,
};
use tokio::sync::Mutex;

fn online_sync_project(server_url: &str, folders: &[&str], additive: &[&str]) -> ProjectConfig {
    ProjectConfig {
        project_name: "Cordelia".to_string(),
        mc_version: "1.20.1".to_string(),
        online: true,
        server_url: Some(server_url.to_string()),
        sync_folders: folders.iter().map(|folder| folder.to_string()).collect(),
        additive_folders: additive.iter().map(|folder| folder.to_string()).collect(),
        ..ProjectConfig::default()
    }
}

async fn seeded_online_state(
    server_url: &str,
    folders: &[&str],
    additive: &[&str],
) -> Mutex<GlobalState> {
    let base = online_sync_project(server_url, folders, additive);
    base.save_config().await.expect("сохранение конфига");
    Mutex::new(GlobalState {
        project_config: base,
        ..GlobalState::default()
    })
}

#[tokio::test]
async fn initialize_refreshes_server_folders_from_server() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("init_sync_folders_refresh").await;
    let state = seeded_online_state(&server.url(), &["mods"], &["configs"]).await;
    let body = launcher_config_body(
        "Cordelia",
        "fabric",
        None,
        Some(&["mods", "configs"]),
        Some(&["resourcepacks", "configs"]),
    );
    mock_get(&mut server, "/v1/launcher/config", 200, &body).await;

    let config = initialize_project_inner(&state, "Cordelia")
        .await
        .expect("конфиг с сервера");

    assert_eq!(
        config.sync_folders,
        vec!["mods".to_string(), "configs".to_string()]
    );
    assert_eq!(
        config.additive_folders,
        vec!["resourcepacks".to_string()],
        "additiveFolders обновляются и не пересекаются с syncFolders"
    );
    let stored = load_config("Cordelia").await.expect("конфиг на диске");
    assert_eq!(
        stored.sync_folders,
        vec!["mods".to_string(), "configs".to_string()]
    );
    assert_eq!(stored.additive_folders, vec!["resourcepacks".to_string()]);
}

#[tokio::test]
async fn initialize_clears_stored_additive_folders_when_field_is_missing() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("init_additive_folders_missing").await;
    let state = seeded_online_state(&server.url(), &["mods"], &["configs"]).await;
    let body = launcher_config_body("Cordelia", "fabric", None, Some(&["mods"]), None);
    mock_get(&mut server, "/v1/launcher/config", 200, &body).await;

    let config = initialize_project_inner(&state, "Cordelia")
        .await
        .expect("конфиг без additiveFolders");

    assert!(
        config.additive_folders.is_empty(),
        "отсутствие additiveFolders на сервере даёт пустой список"
    );
    let stored = load_config("Cordelia").await.expect("конфиг на диске");
    assert!(stored.additive_folders.is_empty());
}

#[tokio::test]
async fn initialize_keeps_stored_server_folders_when_server_unavailable() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("init_sync_folders_offline").await;
    let state = seeded_online_state(&server.url(), &["configs"], &["resourcepacks"]).await;
    mock_get(&mut server, "/v1/launcher/config", 503, "maintenance").await;

    let config = initialize_project_inner(&state, "Cordelia")
        .await
        .expect("недоступность сервера не должна ломать запуск");

    assert_eq!(config.sync_folders, vec!["configs".to_string()]);
    assert_eq!(config.additive_folders, vec!["resourcepacks".to_string()]);
    let stored = load_config("Cordelia").await.expect("конфиг на диске");
    assert_eq!(stored.sync_folders, vec!["configs".to_string()]);
    assert_eq!(stored.additive_folders, vec!["resourcepacks".to_string()]);
}

#[tokio::test]
async fn initialize_recovers_offline_profile_without_server() {
    let _guard = LauncherDirGuard::acquire("initialize_missing_offline").await;
    let state = Mutex::new(GlobalState {
        project_config: offline_project_config("Solo"),
        ..GlobalState::default()
    });

    let config = initialize_project_inner(&state, "Solo")
        .await
        .expect("потерянный конфиг офлайн-профиля восстанавливается из памяти");

    assert!(
        !config.online,
        "офлайн-профиль не должен становиться онлайн"
    );
    assert_eq!(config.mc_version, "1.20.1");
    let restored = load_config("Solo")
        .await
        .expect("восстановленный конфиг должен персиститься");
    assert!(!restored.online);
}

#[tokio::test]
async fn initialize_recovers_corrupt_profile_with_backup() {
    let (_guard, config_dir) = seed_broken_project_config("Solo").await;
    let state = Mutex::new(GlobalState {
        project_config: offline_project_config("Solo"),
        ..GlobalState::default()
    });

    let config = initialize_project_inner(&state, "Solo")
        .await
        .expect("битый конфиг офлайн-профиля восстанавливается без сервера");

    assert!(
        !config.online,
        "офлайн-профиль не должен становиться онлайн"
    );
    assert!(
        config_dir.join("Solo.toml.bak").exists(),
        "битый файл сохраняется в бэкап"
    );
    let restored = load_config("Solo")
        .await
        .expect("конфиг должен быть перезаписан рабочим");
    assert!(!restored.online);
}

#[tokio::test]
async fn unknown_corrupt_profile_never_falls_back_to_empty_default() {
    let (guard, config_dir) = seed_broken_project_config("Solo").await;
    let state = Mutex::new(GlobalState::default());

    let result = initialize_project_inner(&state, "Solo").await;

    assert!(
        config_dir.join("Solo.toml.bak").exists(),
        "битый файл сохраняется в бэкап: {}",
        guard.root().display()
    );
    match result {
        Ok(config) => {
            assert!(
                !config.mc_version.trim().is_empty(),
                "серверное восстановление не должно отдавать пустую версию: {config:?}"
            );
        }
        Err(_) => {
            assert!(
                !config_dir.join("Solo.toml").exists(),
                "при недоступном сервере пустой дефолтный конфиг не должен попадать на диск: {}",
                guard.root().display()
            );
        }
    }
}
