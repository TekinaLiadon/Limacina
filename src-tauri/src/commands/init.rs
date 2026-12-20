use anyhow::Result;
use std::time::Duration;
use tauri::State;
use tokio::sync::Mutex;

use crate::launcher_server::fetch_project_config;
use crate::log_err;
use crate::state::config::{load_repaired_project_config, update_project_config};
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::state::launcher_config::LauncherConfig;
use crate::utils::tauri_err::CommandResult;

const SERVER_FOLDERS_REFRESH_TIMEOUT: Duration = Duration::from_secs(5);

#[tauri::command]
pub async fn initialize_launcher(
    state: State<'_, Mutex<GlobalState>>,
    parent_path: String,
) -> CommandResult<LauncherConfig> {
    Ok(crate::init::init_launcher(&state, &parent_path).await?)
}

#[tauri::command]
pub async fn initialize_project(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
) -> CommandResult<ProjectConfig> {
    let _guard = crate::state::launch_state::try_acquire_launch_step()?;
    Ok(initialize_project_inner(state.inner(), &project_name).await?)
}

async fn initialize_project_inner(
    state: &Mutex<GlobalState>,
    project_name: &str,
) -> Result<ProjectConfig> {
    crate::state::launch_state::clear_launch_cancel();
    let config = load_repaired_project_config(state, project_name).await?;
    Ok(refresh_server_folders(state, config).await)
}

async fn refresh_server_folders(
    state: &Mutex<GlobalState>,
    config: ProjectConfig,
) -> ProjectConfig {
    if !config.online {
        return config;
    }
    let Some(server_url) = config.resolved_server_url() else {
        return config;
    };
    let fetched = tokio::time::timeout(
        SERVER_FOLDERS_REFRESH_TIMEOUT,
        fetch_project_config(&server_url),
    )
    .await;
    let remote = match fetched {
        Ok(Ok(remote)) => remote,
        Ok(Err(e)) => {
            log_err!(
                "[config] Не удалось обновить syncFolders/additiveFolders проекта {}: {e:#}",
                config.project_name
            );
            return config;
        }
        Err(_) => {
            log_err!(
                "[config] Сервер не ответил за 5 секунд при обновлении syncFolders/additiveFolders проекта {}",
                config.project_name
            );
            return config;
        }
    };
    let sync_folders = remote.normalized_sync_folders();
    let additive_folders = remote.normalized_additive_folders();
    if sync_folders == config.sync_folders && additive_folders == config.additive_folders {
        return config;
    }
    match update_project_config(state, async |stored: &mut ProjectConfig| {
        if stored.project_name == config.project_name {
            stored.sync_folders = sync_folders.clone();
            stored.additive_folders = additive_folders.clone();
        }
        Ok(())
    })
    .await
    {
        Ok(updated) if updated.project_name == config.project_name => updated,
        Ok(_) => config,
        Err(e) => {
            log_err!(
                "[config] Не удалось сохранить syncFolders/additiveFolders проекта {}: {e:#}",
                config.project_name
            );
            config
        }
    }
}

#[tauri::command]
pub async fn set_initialized(state: State<'_, Mutex<GlobalState>>) -> CommandResult<ProjectConfig> {
    update_project_config(&state, async |config: &mut ProjectConfig| {
        config.initialized = true;
        Ok(())
    })
    .await
    .map_err(Into::into)
}

#[cfg(test)]
mod initialize_tests {
    use super::initialize_project_inner;
    use crate::state::config::{load_config, seed_broken_project_config};
    use crate::state::dto::{GlobalState, ProjectConfig};
    use crate::test_support::{offline_project_config, LauncherDirGuard, MockEnv};
    use serde_json::json;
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

    fn server_config_body(folders: &[&str], additive: Option<&[&str]>) -> String {
        let mut body = json!({
            "projectName": "Cordelia",
            "mcVersion": "1.20.1",
            "modLoader": "fabric",
            "loaderVersion": null,
            "javaPath": null,
            "jvmArgs": [],
            "minMemory": "-Xms512M",
            "maxMemory": "-Xmx4G",
            "syncFolders": folders,
        });
        if let Some(additive) = additive {
            body["additiveFolders"] = json!(additive);
        }
        body.to_string()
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
        server
            .mock("GET", "/v1/launcher/config")
            .with_status(200)
            .with_body(server_config_body(
                &["mods", "configs"],
                Some(&["resourcepacks", "configs"]),
            ))
            .create_async()
            .await;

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
        server
            .mock("GET", "/v1/launcher/config")
            .with_status(200)
            .with_body(server_config_body(&["mods"], None))
            .create_async()
            .await;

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
        server
            .mock("GET", "/v1/launcher/config")
            .with_status(503)
            .with_body("maintenance")
            .create_async()
            .await;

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
}
