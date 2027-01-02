use super::*;

use crate::test_support::TempDir;

fn write_fake_png(path: &Path, width: u32, height: u32) {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    std::fs::write(path, bytes).unwrap();
}

fn icon_env(tag: &str) -> (TempDir, PathBuf, PathBuf) {
    let dir = TempDir::new(&format!("desktop-{tag}"));
    let appdir = dir.0.join("app");
    let data_home = dir.0.join("data");
    std::fs::create_dir_all(&appdir).unwrap();
    std::fs::create_dir_all(&data_home).unwrap();
    (dir, appdir, data_home)
}

#[test]
fn desktop_entry_renders_required_fields() {
    let entry = render_desktop_entry(
        "Limacina",
        "Лаунчер",
        "\"/opt/Limacina.AppImage\"",
        "com.tekina.limacina",
    );
    assert!(entry.starts_with("[Desktop Entry]\n"));
    assert!(entry.contains("Name=Limacina\n"));
    assert!(entry.contains("Comment=Лаунчер\n"));
    assert!(entry.contains("Exec=\"/opt/Limacina.AppImage\"\n"));
    assert!(entry.contains("Icon=com.tekina.limacina\n"));
    assert!(entry.contains("Categories=Game;\n"));
}

#[test]
fn exec_line_escapes_quotes() {
    assert_eq!(format_exec_line(Path::new("/a\"b\\c")), "\"/a\\\"b\\\\c\"");
}

#[test]
fn exec_line_doubles_percent_signs() {
    assert_eq!(
        format_exec_line(Path::new("/opt/100% Limacina%20.AppImage")),
        "\"/opt/100%% Limacina%%20.AppImage\""
    );
}

#[test]
fn entry_is_current_requires_full_match() {
    let dir = TempDir::new("desktop-entry-current");
    std::fs::create_dir_all(&dir.0).unwrap();
    let entry_path = dir.0.join("com.tekina.limacina.desktop");
    let entry = render_desktop_entry(
        "Limacina",
        "Лаунчер",
        "\"/opt/Limacina.AppImage\"",
        "com.tekina.limacina",
    );
    std::fs::write(&entry_path, &entry).unwrap();

    assert!(
        entry_is_current(&entry_path, &entry),
        "идентичная запись не перезаписывается"
    );

    let renamed = render_desktop_entry(
        "Limacina Reborn",
        "Лаунчер",
        "\"/opt/Limacina.AppImage\"",
        "com.tekina.limacina",
    );
    assert!(
        !entry_is_current(&entry_path, &renamed),
        "смена Name должна приводить к перезаписи файла"
    );

    let reiconed = render_desktop_entry(
        "Limacina",
        "Лаунчер",
        "\"/opt/Limacina.AppImage\"",
        "com.tekina.limacina.new",
    );
    assert!(
        !entry_is_current(&entry_path, &reiconed),
        "смена Icon должна приводить к перезаписи файла"
    );
    assert!(
        !entry_is_current(&dir.0.join("missing.desktop"), &entry),
        "отсутствующий файл должен записываться"
    );
}

#[test]
fn find_largest_png_picks_widest_entry_recursively() {
    let dir = TempDir::new("desktop-icon");
    std::fs::create_dir_all(dir.0.join("hicolor/256x256/apps")).unwrap();
    std::fs::create_dir_all(dir.0.join("hicolor/128x128/apps")).unwrap();
    write_fake_png(&dir.0.join("hicolor/256x256/apps/big.png"), 256, 256);
    write_fake_png(&dir.0.join("hicolor/128x128/apps/small.png"), 128, 128);
    std::fs::write(dir.0.join("hicolor/not-png.txt"), b"junk").unwrap();

    let best = find_largest_png(&dir.0).expect("png должен найтись");

    assert_eq!(
        best,
        dir.0.join("hicolor/256x256/apps/big.png"),
        "выбирается png с наибольшей площадью, независимо от глубины"
    );
}

#[test]
fn find_largest_png_ignores_corrupt_and_missing() {
    let dir = TempDir::new("desktop-icon-broken");
    std::fs::create_dir_all(dir.0.join("icons")).unwrap();
    std::fs::write(dir.0.join("icons/broken.png"), b"not a png").unwrap();

    assert_eq!(
        find_largest_png(&dir.0),
        Some(dir.0.join("icons/broken.png")),
        "битый png — единственный кандидат: выбирается, размер компенсируется фолбэком"
    );
    assert_eq!(
        find_largest_png(&dir.0.join("missing-root")),
        None,
        "несуществующий корень не должен паниковать"
    );
}

#[test]
fn sync_icon_falls_back_to_256x256_for_corrupt_png() {
    let (_dir, appdir, data_home) = icon_env("sync-corrupt");
    std::fs::create_dir_all(appdir.join("usr/share/icons")).unwrap();
    std::fs::write(appdir.join("usr/share/icons/icon.png"), b"not a png").unwrap();

    sync_icon(&appdir, &data_home, "com.tekina.limacina")
        .expect("битый png не должен ломать синхронизацию");

    assert!(
        data_home
            .join("icons/hicolor/256x256/apps/com.tekina.limacina.png")
            .exists(),
        "неизвестный размер подставляется как 256x256"
    );
}

#[test]
fn sync_icon_copies_to_hicolor_apps_dir() {
    let (_dir, appdir, data_home) = icon_env("sync");
    std::fs::create_dir_all(appdir.join("usr/share/icons")).unwrap();
    write_fake_png(&appdir.join("usr/share/icons/icon.png"), 128, 128);

    sync_icon(&appdir, &data_home, "com.tekina.limacina").expect("синхронизация иконки");

    let target = data_home.join("icons/hicolor/128x128/apps/com.tekina.limacina.png");
    assert!(target.exists(), "иконка копируется в hicolor/128x128/apps");

    sync_icon(&appdir, &data_home, "com.tekina.limacina")
        .expect("повторный вызов перезаписывает файл без ошибок");
}

#[test]
fn sync_icon_is_noop_without_icons() {
    let (_dir, appdir, data_home) = icon_env("sync-empty");

    sync_icon(&appdir, &data_home, "com.tekina.limacina").expect("отсутствие иконок — тихий no-op");
    assert!(!data_home.join("icons").exists());
}

#[test]
fn png_dimensions_reads_ihdr() {
    let dir = TempDir::new("desktop-entry-dimensions");
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = dir.0.join("2x3.png");
    write_fake_png(&path, 2, 3);
    assert_eq!(png_dimensions(&path), Some((2, 3)));
}

#[test]
fn largest_png_wins() {
    let dir = TempDir::new("desktop-entry-icons");
    let sub = dir.0.join("128x128");
    std::fs::create_dir_all(&sub).unwrap();
    write_fake_png(&dir.0.join("small.png"), 16, 16);
    write_fake_png(&sub.join("big.png"), 256, 256);
    assert_eq!(find_largest_png(&dir.0), Some(sub.join("big.png")));
}

#[test]
fn largest_png_absent_without_directory() {
    let dir = TempDir::new("desktop-entry-missing");
    assert_eq!(find_largest_png(&dir.0.join("missing")), None);
}
