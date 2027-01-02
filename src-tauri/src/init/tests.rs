use crate::commands::launcher_config::update_launcher_config;
use crate::state::dto::GlobalState;
use crate::state::launcher_config::LauncherConfig;
use crate::test_support::{
    launcher_config_body, mock_get, ConfigFileGuard, LauncherDirGuard, MockEnv, TempDir,
};
use crate::utils::env_info::get_launcher_name;
use std::fs;
use std::path::PathBuf;
use tokio::sync::Mutex;

use super::{ensure_launcher_dirs, init_launcher, init_project_config, InitPaths};

#[tokio::test]
async fn init_project_config_recreates_broken_toml_from_server() {
    let MockEnv {
        dir: guard,
        mut server,
    } = MockEnv::acquire("init_broken_toml").await;
    let body = launcher_config_body("BrokenInit", "vanilla", None, None, None);
    mock_get(&mut server, "/v1/launcher/config", 200, &body).await;

    let base = guard.root().to_string_lossy().to_string();
    let config_dir = guard.root().join("project").join("config");
    fs::create_dir_all(&config_dir).unwrap();
    fs::write(config_dir.join("BrokenInit.toml"), "{ это битый toml").unwrap();

    let config = init_project_config(&base, "BrokenInit", Some(&server.url()))
        .await
        .expect("битый toml должен пересоздаваться с сервера");

    assert_eq!(config.project_name, "BrokenInit");
    assert_eq!(config.mc_version, "1.20.1");
    assert_eq!(config.min_memory, "-Xms512M");
    let restored = fs::read_to_string(config_dir.join("BrokenInit.toml")).unwrap();
    assert!(
        restored.contains("mcVersion"),
        "на диске должен быть свежий конфиг с сервера: {restored}"
    );
    assert!(
        config_dir.join("BrokenInit.toml.broken").exists(),
        "битый toml должен сохраняться рядом для диагностики"
    );
}

#[tokio::test]
async fn init_rejects_traversal_name_before_write() {
    let guard = LauncherDirGuard::acquire("init_traversal_name").await;
    let base = guard.root().to_string_lossy().to_string();

    let result = init_project_config(&base, "../evil", None).await;
    assert!(result.is_err(), "traversal-имя должно отклоняться");

    assert!(!guard.root().join("project").join("evil.toml").exists());
    let config_dir = guard.root().join("project").join("config");
    let written = config_dir
        .read_dir()
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(written, 0, "в config не должно быть записей");
}

#[test]
fn init_paths_reject_traversal_parent() {
    let error = InitPaths::new("/tmp/limacina_test/../etc")
        .expect_err("обход «..» в родительском пути должен отклоняться");
    assert!(
        error.to_string().contains("\"..\""),
        "ошибка должна называть причину: {error}"
    );
}

#[test]
fn init_paths_normalize_separators_and_keep_tail() {
    let paths = InitPaths::new("/tmp/limacina_init_paths_probe/selected")
        .expect("несуществующий хвост допустим");

    assert_eq!(
        paths.base,
        PathBuf::from("/tmp/limacina_init_paths_probe/selected").join(get_launcher_name())
    );
}

#[tokio::test]
async fn init_launcher_keeps_parallel_theme_mutation() {
    let guard = LauncherDirGuard::acquire("init_launcher_race").await;
    let _path_guard = ConfigFileGuard::acquire(guard.root(), "config.json");
    let seeded = LauncherConfig {
        theme: "seed".to_string(),
        ..Default::default()
    };
    seeded.save().expect("сохранение стартового конфига");

    let state = Mutex::new(GlobalState::default());
    let parent = guard.root().to_string_lossy().to_string();
    let expected_path = InitPaths::new(&parent)
        .expect("пути инициализации")
        .base
        .to_string_lossy()
        .to_string();

    let (init_result, theme_result) = tokio::join!(
        init_launcher(&state, &parent),
        update_launcher_config(&state, |config| config.theme = "race-theme".to_string()),
    );
    init_result.expect("инициализация лаунчера");
    theme_result.expect("смена темы");

    let saved = LauncherConfig::load()
        .expect("чтение сохранённого конфига")
        .expect("конфиг должен быть записан");
    assert_eq!(saved.launcher_path, expected_path);
    assert_eq!(
        saved.theme, "race-theme",
        "параллельная смена темы не должна теряться на диске"
    );

    let in_memory = state
        .lock()
        .await
        .launcher_config
        .clone()
        .expect("in-memory конфиг");
    assert_eq!(in_memory.launcher_path, expected_path);
    assert_eq!(in_memory.theme, "race-theme");
}

#[test]
fn init_paths_from_base_maps_project_layout() {
    let base = PathBuf::from("/tmp/limacina_init_paths_probe/base");
    let paths = InitPaths::from_base(base.clone());

    assert_eq!(paths.base, base);
    assert_eq!(paths.project, base.join("project"));
    assert_eq!(paths.config, base.join("project").join("config"));
    assert_eq!(paths.manifest, base.join("manifest"));
    assert_eq!(paths.java, base.join("java"));
}

#[test]
fn init_paths_create_base_dirs_creates_all_folders() {
    let dir = TempDir::new("init_paths_create");
    let base = dir.0.join("launcher");
    let paths = InitPaths::from_base(base.clone());

    paths.create_base_dirs().expect("создание базовых папок");

    for expected in [
        base.clone(),
        base.join("project"),
        base.join("project").join("config"),
        base.join("manifest"),
        base.join("java"),
    ] {
        assert!(
            expected.is_dir(),
            "папка {} должна быть создана",
            expected.display()
        );
    }
}

#[test]
fn init_paths_create_base_dirs_fails_when_base_is_file() {
    let dir = TempDir::new("init_paths_file");
    let blocked = dir.0.join("blocked");
    fs::write(&blocked, b"not a directory").unwrap();
    let paths = InitPaths::from_base(blocked);

    let error = paths
        .create_base_dirs()
        .expect_err("создание папок под файлом должно падать");

    assert!(
        error.to_string().contains("Не удалось создать папку"),
        "ошибка должна называть контекст: {error}"
    );
    assert!(
        format!("{error:#}").contains("os error"),
        "ожидается ошибка файловой системы в причине: {error:#}"
    );
}

#[tokio::test]
async fn ensure_launcher_dirs_creates_dirs_and_returns_base() {
    let dir = TempDir::new("ensure_launcher_dirs_create");
    let parent = dir.0.join("selected");
    let expected =
        crate::utils::env_info::canonicalize_parent_path(parent.to_string_lossy().as_ref())
            .expect("канонический родитель")
            .join(get_launcher_name());

    let base = ensure_launcher_dirs(
        parent.to_string_lossy().as_ref(),
        "Не удалось создать папки",
    )
    .await
    .expect("создание базовых папок");

    assert_eq!(PathBuf::from(base), expected);
    for sub in ["project", "project/config", "manifest", "java"] {
        assert!(
            expected.join(sub).is_dir(),
            "папка {sub} должна быть создана"
        );
    }
}

#[tokio::test]
async fn ensure_launcher_dirs_rejects_traversal_parent() {
    let dir = TempDir::new("ensure_launcher_dirs_traversal");
    let parent = dir.0.join("selected").join("..").join("escape");

    let error = ensure_launcher_dirs(
        parent.to_string_lossy().as_ref(),
        "Не удалось создать папки",
    )
    .await
    .expect_err("обход «..» в пути установки должен отклоняться");

    assert!(
        error.to_string().contains("\"..\""),
        "ошибка должна называть причину: {error}"
    );
    assert!(!dir.0.join("escape").exists());
}

#[tokio::test]
async fn ensure_launcher_dirs_reports_folder_creation_failure() {
    let dir = TempDir::new("ensure_launcher_dirs_blocked");
    let blocked = dir.0.join("blocked");
    fs::write(&blocked, b"not a directory").unwrap();

    let error = ensure_launcher_dirs(
        blocked.to_string_lossy().as_ref(),
        "Не удалось создать папки",
    )
    .await
    .expect_err("создание папок под файлом должно падать");

    assert!(
        error.to_string().contains("Не удалось создать папку"),
        "ошибка должна называть контекст: {error}"
    );
}
