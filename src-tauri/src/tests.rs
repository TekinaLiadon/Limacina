use super::is_first_launch;
use crate::test_support::TempDir;
use serde_json::Value;

fn read_json(raw: &str) -> Value {
    serde_json::from_str(raw).expect("невалидный JSON")
}

fn main_window(config: &Value) -> &Value {
    config["app"]["windows"]
        .as_array()
        .expect("app.windows должен быть массивом")
        .iter()
        .find(|window| {
            window
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("main")
                == "main"
        })
        .expect("окно main не найдено")
}

#[test]
fn window_has_no_decorations_and_keeps_sizes() {
    let config = read_json(include_str!("../tauri.conf.json"));
    let window = main_window(&config);

    assert_eq!(window["decorations"].as_bool(), Some(false));
    assert_eq!(window["width"].as_u64(), Some(960));
    assert_eq!(window["height"].as_u64(), Some(640));
    assert_eq!(window["minWidth"].as_u64(), Some(520));
    assert_eq!(window["minHeight"].as_u64(), Some(560));
    assert_ne!(
        window.get("resizable").and_then(Value::as_bool),
        Some(false)
    );
}

#[test]
fn first_launch_without_saved_window_state() {
    let dir = TempDir::new("first_launch_missing");
    assert!(is_first_launch(&dir.0));
}

#[test]
fn relaunch_with_saved_window_state_is_not_first() {
    let dir = TempDir::new("first_launch_saved");
    std::fs::write(
        dir.0.join(tauri_plugin_window_state::DEFAULT_FILENAME),
        "{}",
    )
    .expect("запись состояния окна");
    assert!(!is_first_launch(&dir.0));
}

#[test]
fn capabilities_allow_window_controls() {
    let capabilities = read_json(include_str!("../capabilities/default.json"));
    let permissions: Vec<&str> = capabilities["permissions"]
        .as_array()
        .expect("permissions должен быть массивом")
        .iter()
        .filter_map(Value::as_str)
        .collect();

    for permission in [
        "core:window:allow-minimize",
        "core:window:allow-close",
        "core:window:allow-toggle-maximize",
        "core:window:allow-start-dragging",
        "core:window:allow-start-resize-dragging",
    ] {
        assert!(permissions.contains(&permission), "нет права {permission}");
    }
    assert!(permissions.contains(&"core:window:allow-set-background-color"));
    assert!(permissions.contains(&"window-state:default"));
}
