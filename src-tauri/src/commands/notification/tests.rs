use super::*;

#[test]
fn candidates_start_with_dev_icons_and_cover_theme_layouts() {
    let candidates = notification_icon_candidates(
        &["com.tekina.limacina".to_string()],
        Some(PathBuf::from("/dev/src-tauri/icons")),
        Some(PathBuf::from("/opt/limacina/bin")),
    );
    assert_eq!(
        candidates.first().map(|p| p.to_string_lossy().into_owned()),
        Some("/dev/src-tauri/icons/32x32.png".to_string())
    );
    assert!(candidates.iter().any(|p| p.to_string_lossy()
        == "/opt/limacina/bin/../share/icons/hicolor/128x128/apps/com.tekina.limacina.png"));
    assert!(candidates
        .iter()
        .any(|p| p.to_string_lossy()
            == "/usr/share/icons/hicolor/32x32/apps/com.tekina.limacina.png"));
    assert!(candidates
        .iter()
        .any(|p| p.to_string_lossy() == "/usr/share/pixmaps/com.tekina.limacina.png"));
}

#[test]
fn candidates_without_dev_and_exe_fall_back_to_system_paths() {
    let candidates = notification_icon_candidates(&["Missing".to_string()], None, None);
    assert!(!candidates.is_empty());
    assert!(candidates
        .iter()
        .all(|p| p.to_string_lossy().starts_with("/usr/share/")));
}
