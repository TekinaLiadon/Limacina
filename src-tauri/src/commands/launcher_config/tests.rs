use super::*;
use crate::state::dto::GlobalState;
use crate::test_support::{ConfigFileGuard, LauncherDirGuard};

fn state_with(config: LauncherConfig) -> Mutex<GlobalState> {
    Mutex::new(GlobalState {
        launcher_config: Some(config),
        ..Default::default()
    })
}

#[tokio::test]
async fn concurrent_updates_persist_both_mutations() {
    let dir_guard = LauncherDirGuard::acquire("launcher_config_concurrent").await;
    let _path_guard = ConfigFileGuard::acquire(dir_guard.root(), "config.json");
    let state = state_with(LauncherConfig {
        launcher_path: dir_guard.root().to_string_lossy().to_string(),
        ..Default::default()
    });

    let (first, second) = tokio::join!(
        update_launcher_config(&state, |config| config.theme = "theme-a".to_string()),
        update_launcher_config(&state, |config| config.debug_mode = true),
    );

    first.expect("первая мутация");
    second.expect("вторая мутация");

    let saved = LauncherConfig::load()
        .expect("чтение сохранённого конфига")
        .expect("конфиг должен быть записан");
    assert_eq!(saved.theme, "theme-a");
    assert!(saved.debug_mode, "параллельная мутация не должна теряться");

    let in_memory = state
        .lock()
        .await
        .launcher_config
        .clone()
        .expect("in-memory конфиг");
    assert_eq!(in_memory.theme, "theme-a");
    assert!(in_memory.debug_mode);
}

#[tokio::test]
async fn failed_write_keeps_in_memory_config_untouched() {
    let dir_guard = LauncherDirGuard::acquire("launcher_config_write_fail").await;
    let blocked = dir_guard.root().join("blocked");
    std::fs::write(&blocked, b"not a directory").expect("файл-заглушка вместо папки");
    let _path_guard = ConfigFileGuard::acquire(dir_guard.root(), "blocked/config.json");
    let state = state_with(LauncherConfig {
        launcher_path: dir_guard.root().to_string_lossy().to_string(),
        theme: "keep".to_string(),
        ..Default::default()
    });

    let error = update_launcher_config(&state, |config| config.theme = "changed".to_string())
        .await
        .expect_err("запись под файлом-заглушкой должна падать");
    assert!(
        error.to_string().contains("Не удалось создать каталог"),
        "ошибка должна называть контекст: {error}"
    );
    assert!(
        format!("{error:#}").contains("os error"),
        "ожидается ошибка записи в причине: {error:#}"
    );

    let in_memory = state
        .lock()
        .await
        .launcher_config
        .clone()
        .expect("in-memory конфиг");
    assert_eq!(
        in_memory.theme, "keep",
        "неудачная запись не должна менять in-memory конфиг"
    );
}

#[tokio::test]
async fn unreadable_config_fails_update_instead_of_default_overwrite() {
    let dir_guard = LauncherDirGuard::acquire("launcher_config_load_fail").await;
    std::fs::create_dir_all(dir_guard.root().join("config.json"))
        .expect("директория вместо конфига");
    let _path_guard = ConfigFileGuard::acquire(dir_guard.root(), "config.json");
    let state = Mutex::new(GlobalState::default());

    let error = update_launcher_config(&state, |config| config.theme = "x".to_string())
        .await
        .expect_err("чтение директории должно вернуть ошибку");

    assert!(
        error
            .to_string()
            .contains("Не удалось прочитать конфиг лаунчера"),
        "ожидается ошибка чтения, получено: {error}"
    );
    assert!(
        state.lock().await.launcher_config.is_none(),
        "in-memory не должен заполняться дефолтом при ошибке чтения"
    );
}

#[tokio::test]
async fn app_init_seed_keeps_parallel_theme_mutation() {
    let dir_guard = LauncherDirGuard::acquire("app_init_config_race").await;
    let _path_guard = ConfigFileGuard::acquire(dir_guard.root(), "config.json");
    let seeded = LauncherConfig {
        theme: "seed".to_string(),
        ..Default::default()
    };
    seeded
        .save()
        .expect("сохранение стартового конфига без install_id");

    let state = Mutex::new(GlobalState::default());

    let (init_result, theme_result) = tokio::join!(
        get_app_init_data_inner(&state),
        update_launcher_config(&state, |config| config.theme = "race-theme".to_string()),
    );
    init_result.expect("инициализация приложения");
    theme_result.expect("смена темы");

    let saved = LauncherConfig::load()
        .expect("чтение сохранённого конфига")
        .expect("конфиг должен быть записан");
    assert_eq!(
        saved.theme, "race-theme",
        "параллельная смена темы не должна теряться на диске"
    );
    assert!(
        saved.install_id.is_some(),
        "сид install_id не должен теряться на диске"
    );

    let in_memory = state
        .lock()
        .await
        .launcher_config
        .clone()
        .expect("in-memory конфиг");
    assert_eq!(
        in_memory.theme, "race-theme",
        "параллельная смена темы не должна откатываться в памяти"
    );
    assert!(
        in_memory.install_id.is_some(),
        "in-memory конфиг должен содержать свежий install_id"
    );
}

#[tokio::test]
async fn init_data_survives_config_read_error() {
    let dir = LauncherDirGuard::acquire("init_data_read_error").await;
    let blocked = dir.root().join("config_dir");
    std::fs::create_dir_all(&blocked).expect("каталог вместо файла конфига");
    let _config_guard = ConfigFileGuard::acquire(dir.root(), "config_dir");
    let state = Mutex::new(GlobalState::default());

    let data = get_app_init_data_inner(&state)
        .await
        .expect("сбой чтения конфига не должен валить инициализацию");

    assert!(
        data.launcher_config.is_none(),
        "при нечитаемом конфиге инициализация продолжает работу без него"
    );
}

#[tokio::test]
async fn save_config_rejects_traversal_parent_without_touching_disk() {
    let dir_guard = LauncherDirGuard::acquire("launcher_config_traversal").await;
    let _path_guard = ConfigFileGuard::acquire(dir_guard.root(), "config.json");
    let state = Mutex::new(GlobalState::default());
    let parent = dir_guard
        .root()
        .join("selected")
        .join("..")
        .join("..")
        .join("escape");

    let error = save_launcher_config_inner(&state, parent.to_string_lossy().into_owned())
        .await
        .expect_err("обход «..» в пути установки должен отклоняться");

    assert!(
        error.to_string().contains("\"..\""),
        "ошибка должна называть причину: {error}"
    );
    assert!(
        state.lock().await.launcher_config.is_none(),
        "конфиг не должен сохраняться при некорректном пути"
    );
    assert!(
        !dir_guard.root().join("escape").exists(),
        "папки за пределами выбранного каталога не должны создаваться"
    );
}

#[tokio::test]
async fn save_config_creates_dirs_and_persists_canonical_path() {
    let dir_guard = LauncherDirGuard::acquire("launcher_config_save").await;
    let _path_guard = ConfigFileGuard::acquire(dir_guard.root(), "config.json");
    let state = Mutex::new(GlobalState::default());
    let parent = dir_guard.root().join("selected");

    let config = save_launcher_config_inner(&state, parent.to_string_lossy().into_owned())
        .await
        .expect("валидный путь установки");

    let expected_base = parent.join(crate::utils::env_info::get_launcher_name());
    assert_eq!(
        std::path::PathBuf::from(&config.launcher_path),
        expected_base
    );
    for dir in ["project", "manifest", "java"] {
        assert!(
            expected_base.join(dir).is_dir(),
            "папка {dir} должна быть создана"
        );
    }

    let saved = LauncherConfig::load()
        .expect("чтение сохраненного конфига")
        .expect("конфиг должен быть записан");
    assert_eq!(saved.launcher_path, config.launcher_path);
}
