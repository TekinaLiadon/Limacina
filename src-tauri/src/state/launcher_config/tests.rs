use super::*;
use crate::test_support::{ConfigFileGuard, EnvVarGuard, LauncherDirGuard};

#[test]
fn config_dir_is_named_after_launcher() {
    let dir = LauncherConfig::config_dir().expect("папка настроек");

    assert_eq!(
        dir.file_name(),
        Some(std::ffi::OsStr::new(
            &crate::utils::env_info::get_launcher_name()
        ))
    );
}

#[tokio::test]
async fn resolve_errors_when_config_unreadable() {
    let dir = LauncherDirGuard::acquire("resolve_unreadable").await;
    let blocked = dir.root().join("config_dir");
    std::fs::create_dir_all(&blocked).expect("каталог вместо файла конфига");
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "config_dir");

    assert!(
        LauncherConfig::resolve_uncached().is_err(),
        "ошибка чтения конфига должна возвращаться наружу, а не глотаться"
    );
}

#[tokio::test]
async fn resolve_uses_configured_launcher_path() {
    let dir = LauncherDirGuard::acquire("resolve_configured").await;
    std::fs::write(
        dir.root().join("config.json"),
        r#"{ "launcherPath": "C:/Games/Limacina" }"#,
    )
    .expect("запись конфига");
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");

    let path = LauncherConfig::resolve_uncached().expect("путь из конфига");

    assert_eq!(path, path_from_mixed_separators("C:/Games/Limacina"));
}

#[tokio::test]
async fn resolve_falls_back_without_config() {
    let dir = LauncherDirGuard::acquire("resolve_fallback").await;
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "missing.json");

    let path = LauncherConfig::resolve_uncached().expect("резервный путь");

    assert_eq!(path, LauncherConfig::fallback_path());
}

#[test]
fn current_project_survives_json_round_trip() {
    let mut config = LauncherConfig {
        launcher_path: "/home/user/Limacina".to_string(),
        ..Default::default()
    };
    config.add_login("Cordelia", "player");
    config.add_project("Cordelia");
    config.add_project("Sandbox");

    let json = serde_json::to_string(&config).expect("сериализация в JSON");
    let parsed: LauncherConfig = serde_json::from_str(&json).expect("разбор JSON");

    assert_eq!(parsed.project_names, vec!["Cordelia", "Sandbox"]);
    assert_eq!(parsed.current_project.as_deref(), Some("Sandbox"));
    assert_eq!(parsed.get_logins("Cordelia"), vec!["player".to_string()]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&json).unwrap()["projects"]["Cordelia"]["logins"]
            [0]["username"],
        "player"
    );
}

#[test]
fn old_config_without_current_project_parses() {
    let json = r#"{ "launcherPath": "/home/user/Limacina", "projectNames": ["Cordelia"] }"#;
    let parsed: LauncherConfig = serde_json::from_str(json).expect("разбор старого JSON");

    assert_eq!(parsed.current_project, None);
    assert!(parsed.has_project("Cordelia"));
    assert!(parsed.auto_update);
}

#[test]
fn old_config_without_install_id_parses_as_none() {
    let json = r#"{ "launcherPath": "/home/user/Limacina", "projectNames": ["Cordelia"] }"#;
    let parsed: LauncherConfig = serde_json::from_str(json).expect("разбор старого JSON");

    assert_eq!(parsed.install_id, None);
}

#[test]
fn install_id_round_trips_as_camel_case_key() {
    let mut config = LauncherConfig {
        launcher_path: "/home/user/Limacina".to_string(),
        ..Default::default()
    };
    config.install_id = Some("v1-0123456789abcdef0123456789abcdef".to_string());

    let json = serde_json::to_string(&config).expect("сериализация в JSON");
    let raw = serde_json::from_str::<serde_json::Value>(&json).unwrap();
    assert_eq!(
        raw["installId"].as_str(),
        Some("v1-0123456789abcdef0123456789abcdef")
    );

    let parsed: LauncherConfig = serde_json::from_str(&json).expect("повторный разбор");
    assert_eq!(
        parsed.install_id.as_deref(),
        Some("v1-0123456789abcdef0123456789abcdef")
    );
}

#[test]
fn normalize_current_project_prefers_saved_then_first() {
    let mut config = LauncherConfig {
        project_names: vec!["Alpha".to_string(), "Beta".to_string()],
        ..Default::default()
    };
    assert!(config.normalize_current_project());
    assert_eq!(config.current_project.as_deref(), Some("Alpha"));
    assert!(!config.normalize_current_project());

    config.current_project = Some("Beta".to_string());
    assert!(!config.normalize_current_project());
    assert_eq!(config.current_project.as_deref(), Some("Beta"));

    config.current_project = Some("Removed".to_string());
    assert!(config.normalize_current_project());
    assert_eq!(config.current_project.as_deref(), Some("Alpha"));

    config.project_names.clear();
    config.current_project = Some("Alpha".to_string());
    assert!(config.normalize_current_project());
    assert_eq!(config.current_project, None);
}

#[test]
fn add_project_is_idempotent() {
    let mut config = LauncherConfig::default();
    config.add_project("Cordelia");
    config.add_project("Cordelia");

    assert_eq!(config.project_names, vec!["Cordelia"]);
}

#[test]
fn remove_project_switches_current_and_drops_logins() {
    let mut config = LauncherConfig::default();
    config.add_project("Cordelia");
    config.add_login("Cordelia", "player");
    config.add_project("Sandbox");
    config.add_login("Sandbox", "builder");

    config.remove_project("Sandbox");

    assert_eq!(config.project_names, vec!["Cordelia"]);
    assert_eq!(config.current_project.as_deref(), Some("Cordelia"));
    assert!(config.get_logins("Sandbox").is_empty());
    assert_eq!(config.get_logins("Cordelia"), vec!["player".to_string()]);
}

#[test]
fn remove_project_keeps_current_when_other_project_removed() {
    let mut config = LauncherConfig::default();
    config.add_project("Cordelia");
    config.add_project("Sandbox");

    config.remove_project("Cordelia");

    assert_eq!(config.project_names, vec!["Sandbox"]);
    assert_eq!(config.current_project.as_deref(), Some("Sandbox"));
}

#[test]
fn remove_last_project_clears_current() {
    let mut config = LauncherConfig::default();
    config.add_project("Cordelia");
    config.add_login("Cordelia", "player");

    config.remove_project("Cordelia");

    assert!(config.project_names.is_empty());
    assert_eq!(config.current_project, None);
    assert!(config.get_logins("Cordelia").is_empty());
}

#[tokio::test]
async fn load_moves_corrupt_config_to_backup_and_falls_back_to_none() {
    let dir = LauncherDirGuard::acquire("corrupt_config").await;
    let path = dir.root().join("config.json");
    fs::write(&path, "not valid json").expect("запись битого конфига");
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");

    let loaded = LauncherConfig::load().expect("битый конфиг не должен ломать загрузку");

    assert!(
        loaded.is_none(),
        "после бэкапа конфиг считается отсутствующим"
    );
    assert!(!path.exists(), "битый конфиг должен быть убран с пути");
    assert!(
        dir.root().join("config.json.bak").exists(),
        "битый конфиг должен быть сохранён в бэкап"
    );
}

#[test]
fn apply_default_project_follows_env_and_existing_state() {
    let _guard = EnvVarGuard::acquire("LAUNCHER_PROJECT_NAME", None);

    let mut config = LauncherConfig::default();
    assert!(!config.apply_default_project());
    assert!(config.project_names.is_empty());

    std::env::set_var("LAUNCHER_PROJECT_NAME", "Avelmor");
    assert!(config.apply_default_project());
    assert_eq!(config.project_names, vec!["Avelmor"]);
    assert_eq!(config.current_project.as_deref(), Some("Avelmor"));

    assert!(
        !config.apply_default_project(),
        "повторный вызов без эффекта"
    );
    assert_eq!(config.project_names.len(), 1);

    let mut kept = LauncherConfig::default();
    kept.add_project("Her");
    kept.current_project = None;
    assert!(!kept.apply_default_project());
    assert_eq!(kept.project_names, vec!["Her"]);
    assert!(kept.current_project.is_none());
}

#[tokio::test]
async fn seed_from_install_dir_creates_dirs_and_persists_config() {
    let dir = LauncherDirGuard::acquire("seed_install_dir").await;
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
    let install = dir.root().join("install");

    let config =
        LauncherConfig::seed_from_install_dir(&install).expect("конфиг из папки установки");

    assert_eq!(PathBuf::from(&config.launcher_path), install);
    for sub in ["project", "manifest", "java"] {
        assert!(
            install.join(sub).is_dir(),
            "папка {sub} должна быть создана"
        );
    }
    let saved = LauncherConfig::load()
        .expect("чтение конфига")
        .expect("конфиг должен быть записан");
    assert_eq!(saved.launcher_path, config.launcher_path);
}

#[tokio::test]
async fn seed_from_install_dir_fails_before_config_write() {
    let dir = LauncherDirGuard::acquire("seed_install_dir_fail").await;
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
    let blocked = dir.root().join("blocked");
    std::fs::write(&blocked, b"not a directory").expect("файл-заглушка вместо папки");

    let error = LauncherConfig::seed_from_install_dir(&blocked)
        .expect_err("создание папок под файлом-заглушкой должно падать");

    assert!(
        error.to_string().contains("os error"),
        "ожидается ошибка создания папок, получено: {error}"
    );
    assert!(
        !dir.root().join("config.json").exists(),
        "конфиг не должен записываться при неудачном создании папок"
    );
}

#[test]
fn behavior_flags_default_to_disabled() {
    let json = r#"{ "launcherPath": "/home/user/Limacina" }"#;
    let parsed: LauncherConfig = serde_json::from_str(json).expect("разбор JSON");

    assert!(!parsed.debug_mode);
    assert!(!parsed.start_with_system);
    assert!(!parsed.close_after_launch);
    assert!(!parsed.minimize_to_tray);
    assert!(parsed.keep_old_configs);
}
