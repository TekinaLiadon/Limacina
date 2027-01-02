use super::*;

use std::sync::Arc;
use std::time::Duration;

use crate::minecraft::process::TestGameSessionGuard;
use crate::state::config::{
    load_config, project_config_write_lock, seed_broken_project_config, slow_java_path_update,
};
use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
use crate::state::launch_state::try_acquire_launch_step;
use crate::state::launcher_config::LauncherConfig;
use crate::test_support::{
    launcher_config_body, lock_game_registry_tests, lock_launch_step_tests, mock_get,
    mock_get_expect, ConfigFileGuard, LauncherDirGuard, MockEnv,
};
use crate::utils::errors::LauncherError;
use tokio::sync::Mutex;

use super::{
    activate_project, add_offline_profile, add_server_profile, commit_new_project,
    delete_named_project, delete_project_files, get_server_connect_url, persist_new_project,
    register_project_or_rollback,
};

fn empty_state() -> Mutex<GlobalState> {
    Mutex::new(GlobalState {
        launcher_config: Some(LauncherConfig::default()),
        ..GlobalState::default()
    })
}

fn assert_project_exists_error(error: anyhow::Error, path: &std::path::Path) {
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::ProjectExists(_))
        ),
        "ожидается ProjectExists: {error:#}"
    );
    assert!(!path.exists(), "файлов быть не должно: {}", path.display());
}

#[tokio::test]
async fn commit_new_project_creates_mods_dir_only_when_requested() {
    let guard = LauncherDirGuard::acquire("commit_new_project_mods").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let state = empty_state();

    let without_mods = ProjectConfig {
        project_name: "Plain".to_string(),
        mc_version: "1.20.1".to_string(),
        ..ProjectConfig::default()
    };
    let committed = commit_new_project(&state, without_mods, false)
        .await
        .expect("профиль без папки модов");
    assert_eq!(committed.project_name, "Plain");
    assert!(
        load_config("Plain").await.is_ok(),
        "конфиг нового профиля персистится"
    );
    assert!(
        !guard
            .root()
            .join("project")
            .join("Plain")
            .join("mods")
            .exists(),
        "без флага папка модов не создаётся"
    );

    let with_mods = ProjectConfig {
        project_name: "Loaded".to_string(),
        mc_version: "1.20.1".to_string(),
        ..ProjectConfig::default()
    };
    commit_new_project(&state, with_mods, true)
        .await
        .expect("профиль с папкой модов");
    assert!(
        guard
            .root()
            .join("project")
            .join("Loaded")
            .join("mods")
            .exists(),
        "с флагом папка модов создаётся"
    );

    let active = state.lock().await;
    assert_eq!(
        active.project_config.project_name, "Loaded",
        "созданный профиль становится текущим"
    );
    assert!(
        active
            .launcher_config
            .as_ref()
            .expect("конфиг лаунчера")
            .has_project("Loaded"),
        "профиль регистрируется в конфиге лаунчера"
    );
}

#[tokio::test]
async fn commit_new_project_rejects_registered_name_without_writing_files() {
    let guard = LauncherDirGuard::acquire("commit_new_project_dup").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let state = empty_state();
    state
        .lock()
        .await
        .launcher_config
        .as_mut()
        .expect("конфиг лаунчера")
        .add_project("Dup");
    let config = ProjectConfig {
        project_name: "Dup".to_string(),
        ..ProjectConfig::default()
    };

    let error = commit_new_project(&state, config, true)
        .await
        .expect_err("зарегистрированное имя должно отклоняться");

    assert_project_exists_error(error, &guard.root().join("project").join("Dup"));
    assert!(
        load_config("Dup").await.is_err(),
        "конфиг отклонённого профиля не сохраняется"
    );
}

#[tokio::test]
async fn offline_profile_persists_selected_loader_and_offline_flag() {
    let guard = LauncherDirGuard::acquire("profile_offline_loader").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let state = empty_state();

    let config = add_offline_profile(
        &state,
        "Fabricy",
        "1.20.1",
        ModLoader::Fabric,
        Some("0.16.9".to_string()),
    )
    .await
    .expect("офлайн-профиль с лоадером создаётся");

    assert!(!config.online, "офлайн-профиль не должен быть сетевым");
    assert_eq!(config.mod_loader, ModLoader::Fabric);
    assert_eq!(config.loader_version.as_deref(), Some("0.16.9"));
    assert_eq!(config.server_url, None);

    let saved = load_config("Fabricy").await.expect("конфиг читается");
    assert!(!saved.online, "офлайн-флаг должен сохраняться на диске");
    assert_eq!(saved.mod_loader, ModLoader::Fabric);
    assert_eq!(saved.loader_version.as_deref(), Some("0.16.9"));
    assert_eq!(saved.server_url, None);
}

#[tokio::test]
async fn parallel_creates_with_same_name_leave_single_profile() {
    let guard = LauncherDirGuard::acquire("profile_create_race").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let state = empty_state();

    let (first, second) = tokio::join!(
        add_offline_profile(&state, "Dup", "1.20.1", ModLoader::Vanilla, None),
        add_offline_profile(&state, "Dup", "1.20.1", ModLoader::Vanilla, None),
    );

    let winners = usize::from(first.is_ok()) + usize::from(second.is_ok());
    assert_eq!(winners, 1, "ровно один create должен победить");
    let loser = if first.is_ok() { second } else { first };
    let error = loser.expect_err("проигравший должен получить ошибку");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::ProjectExists(_))
        ),
        "ожидается ProjectExists: {error:#}"
    );

    let config_dir = guard.root().join("project").join("config");
    assert!(
        config_dir.join("Dup.toml").exists(),
        "конфиг победителя на месте"
    );
    let saved = load_config("Dup")
        .await
        .expect("конфиг победителя должен читаться");
    assert_eq!(saved.mc_version, "1.20.1");
    assert!(
        guard
            .root()
            .join("project")
            .join("Dup")
            .join("mods")
            .exists(),
        "папка победителя на месте"
    );
    assert!(
        state
            .lock()
            .await
            .launcher_config
            .as_ref()
            .expect("конфиг лаунчера")
            .has_project("Dup"),
        "проект зарегистрирован"
    );
}

#[tokio::test]
async fn offline_profile_requires_minecraft_version() {
    let state = empty_state();

    let error = add_offline_profile(&state, "Solo", "   ", ModLoader::Vanilla, None)
        .await
        .expect_err("пустая версия Minecraft должна отклоняться");

    assert!(
        error.to_string().contains("Выберите версию Minecraft"),
        "ошибка должна объяснять проблему: {error}"
    );
}

#[tokio::test]
async fn offline_profile_requires_loader_version_for_loaders() {
    let state = empty_state();

    for loader in [ModLoader::Fabric, ModLoader::Forge, ModLoader::NeoForge] {
        let error = add_offline_profile(
            &state,
            "Solo",
            "1.20.1",
            loader.clone(),
            Some("   ".to_string()),
        )
        .await
        .expect_err("лоадер без версии должен отклоняться");
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::LoaderNotSelected)
            ),
            "ожидается LoaderNotSelected для {loader:?}: {error:#}"
        );
    }
}

#[tokio::test]
async fn add_server_profile_creates_registered_active_profile() {
    let MockEnv { dir, mut server } = MockEnv::acquire("profile_server_create").await;
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
    std::fs::create_dir_all(dir.root().join("project").join("config"))
        .expect("создание папок проекта");
    let body = launcher_config_body("Remote", "vanilla", None, None, None);
    mock_get(&mut server, "/v1/launcher/config", 200, &body).await;
    let state = empty_state();

    let config = add_server_profile(&state, &server.url())
        .await
        .expect("профиль сервера создаётся");

    assert_eq!(config.project_name, "Remote");
    assert!(config.online, "профиль сервера должен быть онлайн");
    assert!(
        !config.initialized,
        "новый профиль не должен считаться установленным"
    );
    assert_eq!(
        config.server_url.as_deref(),
        Some(server.url().as_str()),
        "адрес сервера нормализуется и сохраняется"
    );
    assert_eq!(config.mc_version, "1.20.1");
    assert_eq!(config.max_memory, "-Xmx4G");

    let saved = load_config("Remote")
        .await
        .expect("конфиг профиля персистится");
    assert!(saved.online);
    assert_eq!(saved.server_url.as_deref(), Some(server.url().as_str()));

    let guard = state.lock().await;
    let launcher_config = guard.launcher_config.as_ref().expect("конфиг лаунчера");
    assert!(
        launcher_config.has_project("Remote"),
        "профиль регистрируется в конфиге лаунчера"
    );
    assert_eq!(
        guard.project_config.project_name, "Remote",
        "созданный профиль становится текущим"
    );
}

#[tokio::test]
async fn add_server_profile_rejects_empty_url() {
    let state = empty_state();

    let error = add_server_profile(&state, "   ")
        .await
        .expect_err("пустой адрес сервера должен отклоняться");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::ServerUrlMissing)
        ),
        "ожидается ServerUrlMissing: {error:#}"
    );
}

#[tokio::test]
async fn create_waits_until_inflight_config_write_releases() {
    let guard = LauncherDirGuard::acquire("profile_create_waits_lock").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let state = Arc::new(empty_state());
    let task_state = Arc::clone(&state);
    let _write_lock = project_config_write_lock().await;

    let task = tokio::spawn(async move {
        add_offline_profile(&task_state, "Waited", "1.20.1", ModLoader::Vanilla, None).await
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        !task.is_finished(),
        "создание профиля должно ждать освобождения блокировки конфига"
    );

    drop(_write_lock);
    let created = task
        .await
        .expect("задача создания не должна паниковать")
        .expect("создание после снятия блокировки");
    assert_eq!(created.project_name, "Waited");
    assert!(
        state.lock().await.project_config.project_name == "Waited",
        "профиль должен активироваться после создания"
    );
}

#[tokio::test]
async fn create_over_corrupt_toml_backs_up_broken_file() {
    let (guard, config_dir) = seed_broken_project_config("Dup").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");

    let state = empty_state();
    let config = add_offline_profile(&state, "Dup", "1.20.1", ModLoader::Vanilla, None)
        .await
        .expect("битый конфиг не должен блокировать создание");

    assert_eq!(config.project_name, "Dup");
    assert!(
        config_dir.join("Dup.toml.bak").exists(),
        "битый toml должен сохраниться в .bak"
    );
    let saved = load_config("Dup")
        .await
        .expect("новый конфиг должен читаться");
    assert_eq!(saved.mc_version, "1.20.1");
}

#[tokio::test]
async fn create_rejects_name_registered_in_launcher_config() {
    let guard = LauncherDirGuard::acquire("profile_create_registered").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let mut base = empty_state().into_inner();
    base.launcher_config
        .as_mut()
        .expect("конфиг лаунчера")
        .add_project("Reg");
    let state = Mutex::new(base);

    let error = add_offline_profile(&state, "Reg", "1.20.1", ModLoader::Vanilla, None)
        .await
        .expect_err("зарегистрированное имя должно отклоняться");

    assert_project_exists_error(error, &guard.root().join("project").join("Reg"));
}

fn seed_project_mods(root: &std::path::Path, name: &str) -> std::path::PathBuf {
    let project_dir = root.join("project").join(name);
    std::fs::create_dir_all(project_dir.join("mods")).expect("создание папки проекта");
    std::fs::write(project_dir.join("mods").join("mod.jar"), b"x").expect("создание мода");
    project_dir
}

fn state_with_current(project_name: &str) -> GlobalState {
    GlobalState {
        project_config: ProjectConfig {
            project_name: project_name.to_string(),
            mc_version: "1.20.1".to_string(),
            ..ProjectConfig::default()
        },
        session: None,
        launcher_config: Some(LauncherConfig::default()),
        app_version: String::new(),
    }
}

#[tokio::test]
async fn activate_project_survives_parallel_settings_save() {
    let _guard = LauncherDirGuard::acquire("activate_race").await;
    let activated = ProjectConfig {
        project_name: "NewActive".to_string(),
        mc_version: "1.21.1".to_string(),
        ..ProjectConfig::default()
    };
    activated
        .save_config()
        .await
        .expect("сохранение конфига нового профиля");
    let state = Mutex::new(state_with_current("Starter"));

    let (save_result, activate_result) = tokio::join!(
        slow_java_path_update(&state),
        activate_project(&state, &activated)
    );
    save_result.expect("параллельное сохранение настроек");
    activate_result.expect("активация профиля");

    let current = state.lock().await.project_config.clone();
    assert_eq!(
        current.project_name, "NewActive",
        "параллельное сохранение настроек не должно откатывать активацию профиля"
    );
    assert_eq!(current.mc_version, "1.21.1");
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn delete_switch_survives_parallel_settings_save() {
    let _step_lock = lock_launch_step_tests();
    let guard = LauncherDirGuard::acquire("delete_switch_race").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    for name in ["Old", "Next"] {
        ProjectConfig {
            project_name: name.to_string(),
            mc_version: "1.20.1".to_string(),
            ..ProjectConfig::default()
        }
        .save_config()
        .await
        .expect("сохранение конфига проекта");
    }
    let project_dir = guard.root().join("project").join("Old");
    std::fs::create_dir_all(&project_dir).expect("создание папки проекта");

    let mut state = state_with_current("Old");
    if let Some(config) = state.launcher_config.as_mut() {
        config.add_project("Old");
        config.add_project("Next");
        config.current_project = Some("Next".to_string());
    }
    let state = Mutex::new(state);

    let (save_result, delete_result) = tokio::join!(
        slow_java_path_update(&state),
        delete_named_project(&state, "Old")
    );
    save_result.expect("параллельное сохранение настроек");
    delete_result.expect("удаление проекта");

    let current = state.lock().await;
    assert_eq!(
        current.project_config.project_name, "Next",
        "параллельное сохранение настроек не должно откатывать переключение после удаления"
    );
    assert!(current.session.is_none());
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn delete_named_project_targets_the_named_project_not_the_current_one() {
    let _step_lock = lock_launch_step_tests();
    let guard = LauncherDirGuard::acquire("delete_named_not_current").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    for name in ["Alpha", "Beta"] {
        ProjectConfig {
            project_name: name.to_string(),
            mc_version: "1.20.1".to_string(),
            ..ProjectConfig::default()
        }
        .save_config()
        .await
        .expect("сохранение конфига проекта");
        seed_project_mods(guard.root(), name);
    }

    let mut state = state_with_current("Beta");
    if let Some(config) = state.launcher_config.as_mut() {
        config.add_project("Alpha");
        config.add_project("Beta");
    }
    let state = Mutex::new(state);

    let config = delete_named_project(&state, "Alpha")
        .await
        .expect("удаление именованного проекта");

    assert!(
        !guard.root().join("project").join("Alpha").exists(),
        "папка Alpha должна удалиться"
    );
    assert!(
        !guard
            .root()
            .join("project")
            .join("config")
            .join("Alpha.toml")
            .exists(),
        "конфиг Alpha должен удалиться"
    );
    assert!(
        guard
            .root()
            .join("project")
            .join("config")
            .join("Beta.toml")
            .exists(),
        "конфиг текущего Beta должен остаться"
    );
    assert!(
        guard
            .root()
            .join("project")
            .join("Beta")
            .join("mods")
            .join("mod.jar")
            .exists(),
        "файлы текущего Beta должны остаться"
    );

    let current = state.lock().await;
    assert_eq!(
        current.project_config.project_name, "Beta",
        "удаление чужого проекта не должно менять текущий"
    );
    assert_eq!(
        config.current_project.as_deref(),
        Some("Beta"),
        "current_project в конфиге не должен сбрасываться на первый из списка"
    );
    assert!(!config.has_project("Alpha"));
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn delete_named_project_rejects_unknown_name() {
    let _step_lock = lock_launch_step_tests();
    let guard = LauncherDirGuard::acquire("delete_named_unknown").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let state = Mutex::new(state_with_current("Beta"));

    let error = delete_named_project(&state, "Ghost")
        .await
        .expect_err("неизвестное имя должно отклоняться");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error:#}"
    );
    assert!(
        !guard.root().join("project").join("Ghost").exists(),
        "файлов быть не должно"
    );
}

#[cfg(unix)]
#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn delete_named_project_aborts_when_toml_removal_fails() {
    let _step_lock = lock_launch_step_tests();
    use std::os::unix::fs::PermissionsExt;

    let guard = LauncherDirGuard::acquire("delete_toml_locked").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let project_dir = seed_project_mods(guard.root(), "Cordelia");
    let config_dir = guard.root().join("project").join("config");
    std::fs::create_dir_all(&config_dir).expect("создание папки конфигов");
    std::fs::write(config_dir.join("Cordelia.toml"), b"toml").expect("создание TOML");

    let state = Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: "Cordelia".to_string(),
            ..ProjectConfig::default()
        },
        session: Some(crate::state::dto::SessionTokens {
            access_token: "token".to_string(),
            uuid: "uuid".to_string(),
            username: "player".to_string(),
            project_name: "Cordelia".to_string(),
        }),
        launcher_config: Some(LauncherConfig::default()),
        app_version: String::new(),
    });
    state
        .lock()
        .await
        .launcher_config
        .as_mut()
        .expect("конфиг лаунчера")
        .add_project("Cordelia");

    std::fs::set_permissions(&config_dir, std::fs::Permissions::from_mode(0o555))
        .expect("запрет записи в папку конфигов");
    let result = delete_named_project(&state, "Cordelia").await;
    std::fs::set_permissions(&config_dir, std::fs::Permissions::from_mode(0o755))
        .expect("возврат прав");

    result.expect_err("сбой удаления TOML должен останавливать удаление проекта");

    assert!(
        state
            .lock()
            .await
            .launcher_config
            .as_ref()
            .expect("конфиг лаунчера")
            .has_project("Cordelia"),
        "реестр не должен обновляться до успешного удаления файлов: проект остаётся переудаляемым"
    );
    assert!(
        project_dir.exists(),
        "файлы проекта не должны удаляться при сбое удаления TOML"
    );
    assert!(
        config_dir.join("Cordelia.toml").exists(),
        "TOML должен остаться на месте при сбое"
    );
    {
        let guard = state.lock().await;
        assert_ne!(
            guard.project_config.project_name, "Cordelia",
            "активный профиль не должен оставаться на полуудалённом проекте"
        );
        assert!(
            guard.session.is_none(),
            "сессия удалённого профиля не должна переживать сбой удаления"
        );
    }
}

#[tokio::test]
async fn register_failure_rolls_back_profile_files() {
    let guard = LauncherDirGuard::acquire("profile_register_rollback").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let mut base = empty_state().into_inner();
    base.launcher_config
        .as_mut()
        .expect("конфиг лаунчера")
        .add_project("Dup");
    let state = Mutex::new(base);
    let config = ProjectConfig {
        project_name: "Dup".to_string(),
        mc_version: "1.20.1".to_string(),
        ..ProjectConfig::default()
    };

    persist_new_project(&config)
        .await
        .expect("запись конфига нового профиля");
    let error = register_project_or_rollback(&state, &config)
        .await
        .expect_err("повторная регистрация должна падать");

    assert_project_exists_error(
        error,
        &guard.root().join("project").join("config").join("Dup.toml"),
    );
    assert!(
        !guard.root().join("project").join("Dup").exists(),
        "папка незарегистрированного профиля должна откатываться"
    );
    assert!(
        load_config("Dup").await.is_err(),
        "orphan-TOML не должен блокировать повторное использование имени"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn server_profile_register_failure_rolls_back_and_name_is_reusable() {
    use std::os::unix::fs::PermissionsExt;

    let MockEnv { dir, mut server } = MockEnv::acquire("profile_server_rollback").await;
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
    std::fs::create_dir_all(dir.root().join("project").join("config"))
        .expect("создание папок проекта");
    let body = launcher_config_body("Rollback", "vanilla", None, None, None);
    let mock = mock_get_expect(&mut server, "/v1/launcher/config", 200, &body, 2).await;
    let state = empty_state();

    std::fs::set_permissions(dir.root(), std::fs::Permissions::from_mode(0o555))
        .expect("запрет записи конфига лаунчера");
    let first = add_server_profile(&state, &server.url()).await;
    std::fs::set_permissions(dir.root(), std::fs::Permissions::from_mode(0o755))
        .expect("возврат прав");

    first.expect_err("сбой регистрации должен падать");

    assert!(
        !dir.root()
            .join("project")
            .join("config")
            .join("Rollback.toml")
            .exists(),
        "orphan-TOML должен откатываться после сбоя регистрации"
    );
    assert!(
        !state
            .lock()
            .await
            .launcher_config
            .as_ref()
            .expect("конфиг лаунчера")
            .has_project("Rollback"),
        "проект не должен регистрироваться при сбое"
    );

    let retried = add_server_profile(&state, &server.url())
        .await
        .expect("имя профиля должно переиспользоваться после отката");
    assert_eq!(retried.project_name, "Rollback");
    mock.assert_async().await;
}

#[tokio::test]
async fn delete_project_files_removes_dir_toml_and_manifest() {
    let guard = LauncherDirGuard::acquire("delete_project_files").await;
    let project_dir = seed_project_mods(guard.root(), "Test");

    let config_dir = guard.root().join("project").join("config");
    std::fs::create_dir_all(&config_dir).expect("создание папки конфигов");
    std::fs::write(config_dir.join("Test.toml"), b"toml").expect("создание TOML");
    std::fs::write(config_dir.join("Test.models.json"), b"[]").expect("создание манифеста моделей");
    std::fs::write(config_dir.join("Other.toml"), b"toml").expect("создание чужого TOML");

    let manifest_dir = guard.root().join("manifest");
    std::fs::create_dir_all(&manifest_dir).expect("создание папки манифестов");
    std::fs::write(manifest_dir.join("installed_Test.json"), b"{}").expect("создание манифеста");

    let journal_manifest_dir = guard.root().join("project").join("manifest");
    std::fs::create_dir_all(&journal_manifest_dir).expect("создание папки журналов");
    std::fs::write(
        journal_manifest_dir.join("install_journal_Test.json"),
        b"{}",
    )
    .expect("создание журнала установки");

    delete_project_files("Test")
        .await
        .expect("удаление файлов проекта");

    assert!(!project_dir.exists());
    assert!(!config_dir.join("Test.toml").exists());
    assert!(!config_dir.join("Test.models.json").exists());
    assert!(!manifest_dir.join("installed_Test.json").exists());
    assert!(!journal_manifest_dir
        .join("install_journal_Test.json")
        .exists());
    assert!(config_dir.exists());
    assert!(config_dir.join("Other.toml").exists());
}

#[tokio::test]
async fn delete_project_files_treats_missing_artifacts_as_success() {
    let _guard = LauncherDirGuard::acquire("delete_project_files_missing").await;

    delete_project_files("Ghost")
        .await
        .expect("удаление несуществующих артефактов должно быть успехом");
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn delete_named_project_rejects_busy_launch_step() {
    let _step_lock = lock_launch_step_tests();
    let _guard = LauncherDirGuard::acquire("delete_busy_launch_step").await;
    let state = Mutex::new(state_with_current("Beta"));

    let held = try_acquire_launch_step().expect("захват шага запуска");
    let error = delete_named_project(&state, "Beta")
        .await
        .expect_err("занятый шаг запуска должен отклонять удаление");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::LaunchInProgress)
        ),
        "ожидается LaunchInProgress: {error:#}"
    );

    drop(held);
    let error = delete_named_project(&state, "Beta")
        .await
        .expect_err("после освобождения шага удаление доходит до проверки имени");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается отказ «проект не найден», а не шаг запуска: {error:#}"
    );
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn delete_named_project_rejects_running_game_before_mutations() {
    let _step_lock = lock_launch_step_tests();
    let _registry_lock = lock_game_registry_tests();
    let guard = LauncherDirGuard::acquire("delete_running_game").await;
    let _config_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let project_dir = seed_project_mods(guard.root(), "Gamey");
    ProjectConfig {
        project_name: "Gamey".to_string(),
        mc_version: "1.20.1".to_string(),
        ..ProjectConfig::default()
    }
    .save_config()
    .await
    .expect("сохранение конфига проекта");

    let mut state = state_with_current("Gamey");
    if let Some(config) = state.launcher_config.as_mut() {
        config.add_project("Gamey");
    }
    state.session = Some(crate::state::dto::SessionTokens {
        access_token: "token".to_string(),
        uuid: "uuid".to_string(),
        username: "GamePlayer".to_string(),
        project_name: "Gamey".to_string(),
    });
    let state = Mutex::new(state);

    let session = TestGameSessionGuard::acquire("Gamey", "GamePlayer");

    let error = delete_named_project(&state, "Gamey")
        .await
        .expect_err("запущенная игра должна блокировать удаление");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::ProjectGameRunning(_, _))
        ),
        "ожидается ProjectGameRunning: {error:#}"
    );
    let message = error.to_string();
    assert!(
        message.contains("Gamey") && message.contains("GamePlayer"),
        "ошибка должна называть проект и игрока: {message}"
    );

    assert!(
        project_dir.join("mods").join("mod.jar").exists(),
        "файлы проекта не должны удаляться"
    );
    assert!(
        guard
            .root()
            .join("project")
            .join("config")
            .join("Gamey.toml")
            .exists(),
        "конфиг проекта не должен удаляться"
    );
    {
        let snapshot = state.lock().await;
        assert!(
            snapshot
                .launcher_config
                .as_ref()
                .expect("конфиг лаунчера")
                .has_project("Gamey"),
            "проект не должен сниматься с регистрации"
        );
        assert_eq!(
            snapshot.project_config.project_name, "Gamey",
            "активный профиль не должен переключаться"
        );
        assert!(snapshot.session.is_some(), "сессия не должна сбрасываться");
    }

    drop(session);

    delete_named_project(&state, "Gamey")
        .await
        .expect("после завершения игры удаление проходит");

    assert!(!project_dir.exists(), "папка проекта удаляется");
    assert!(
        !state
            .lock()
            .await
            .launcher_config
            .as_ref()
            .expect("конфиг лаунчера")
            .has_project("Gamey"),
        "проект снимается с регистрации"
    );
}

#[tokio::test]
async fn connect_url_resolves_the_named_project_config() {
    let _guard = LauncherDirGuard::acquire("connect_url_named").await;
    ProjectConfig {
        project_name: "Cordelia".to_string(),
        server_url: Some("launcher.example.com".to_string()),
        ..ProjectConfig::default()
    }
    .save_config()
    .await
    .expect("сохранение конфига проекта");

    let url = get_server_connect_url("Cordelia".to_string())
        .await
        .expect("ссылка подключения резолвится из конфига названного проекта");

    assert_eq!(url, "https://launcher.example.com");
}

#[tokio::test]
async fn connect_url_reads_the_named_project_not_another_one_on_disk() {
    let _guard = LauncherDirGuard::acquire("connect_url_named_choice").await;
    ProjectConfig {
        project_name: "Beta".to_string(),
        server_url: Some("https://beta.example.com".to_string()),
        ..ProjectConfig::default()
    }
    .save_config()
    .await
    .expect("сохранение конфига Beta");
    ProjectConfig {
        project_name: "Alpha".to_string(),
        server_url: Some("https://alpha.example.com".to_string()),
        ..ProjectConfig::default()
    }
    .save_config()
    .await
    .expect("сохранение конфига Alpha");

    let url = get_server_connect_url("Alpha".to_string())
        .await
        .expect("ссылка резолвится для названного проекта");

    assert_eq!(url, "https://alpha.example.com");
}

#[tokio::test]
async fn connect_url_rejects_offline_profile() {
    let _guard = LauncherDirGuard::acquire("connect_url_offline").await;
    ProjectConfig {
        project_name: "Solo".to_string(),
        online: false,
        ..ProjectConfig::default()
    }
    .save_config()
    .await
    .expect("сохранение конфига проекта");

    let error = get_server_connect_url("Solo".to_string())
        .await
        .expect_err("офлайн-профиль должен отклонять ссылку подключения");

    assert_eq!(error.code, "offline_profile");
    assert!(
        error.message.contains("серверных профилях"),
        "ошибка должна объяснять ограничение: {}",
        error.message
    );
}

#[tokio::test]
async fn connect_url_errors_for_missing_project_config() {
    let _guard = LauncherDirGuard::acquire("connect_url_missing").await;

    let error = get_server_connect_url("Ghost".to_string())
        .await
        .expect_err("отсутствующий конфиг должен отклонять ссылку подключения");

    assert!(
        error.message.contains("Ghost"),
        "ошибка должна называть проект: {}",
        error.message
    );
}

mod refresh_manifests_tests {
    use super::purge_manifest_index_cache;
    use crate::test_support::{LauncherDirGuard, TempDir};
    use std::fs;

    fn seed_cache(dir: &std::path::Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("vanilla_index.json"), b"{}").unwrap();
        fs::write(dir.join("forge.json"), b"{}").unwrap();
        fs::write(dir.join("fabric_0.16.9.json"), b"{}").unwrap();
        fs::write(dir.join("forge_47.2.0.json"), b"{}").unwrap();
        fs::write(dir.join("not-a-cache.txt"), b"keep me").unwrap();
    }

    #[tokio::test]
    async fn purge_counts_only_removed_index_files() {
        let guard = LauncherDirGuard::acquire("manifest_purge").await;
        let manifest_dir = guard.root().join("manifest");
        seed_cache(&manifest_dir);

        let removed = purge_manifest_index_cache(&manifest_dir)
            .await
            .expect("очистка кешей");

        assert_eq!(
            removed, 3,
            "инсталлерный forge_*.json и чужой файл не считаются: {removed}"
        );
        assert!(!manifest_dir.join("vanilla_index.json").exists());
        assert!(!manifest_dir.join("forge.json").exists());
        assert!(!manifest_dir.join("fabric_0.16.9.json").exists());
        assert!(
            manifest_dir.join("forge_47.2.0.json").exists(),
            "манифесты, созданные инсталлером, не трогаются"
        );
        assert!(manifest_dir.join("not-a-cache.txt").exists());
    }

    #[tokio::test]
    async fn purge_returns_zero_for_missing_dir() {
        let guard = LauncherDirGuard::acquire("manifest_purge_missing").await;
        let manifest_dir = guard.root().join("manifest");

        let removed = purge_manifest_index_cache(&manifest_dir)
            .await
            .expect("отсутствующий каталог — не ошибка");

        assert_eq!(removed, 0);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn purge_skips_files_that_cannot_be_deleted() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new("manifest_purge_readonly");
        let manifest_dir = dir.0.join("manifest");
        seed_cache(&manifest_dir);
        fs::set_permissions(&manifest_dir, fs::Permissions::from_mode(0o500))
            .expect("каталог без права на запись");

        let removed = purge_manifest_index_cache(&manifest_dir)
            .await
            .expect("неудачи удаления не должны прерывать очистку");

        fs::set_permissions(&manifest_dir, fs::Permissions::from_mode(0o755))
            .expect("восстановление прав");
        assert_eq!(
            removed, 0,
            "счётчик не должен врать при неудачных удалениях: {removed}"
        );
        assert!(manifest_dir.join("vanilla_index.json").exists());
    }
}
