use super::{backup_corrupt_file, compare_versions, last_lines, release_version, truncate_chars};
use crate::test_support::TempDir;
use std::cmp::Ordering;

#[test]
fn truncate_chars_keeps_text_within_limit_untouched() {
    assert_eq!(truncate_chars("", 5), "");
    assert_eq!(truncate_chars("hello", 5), "hello");
    assert_eq!(truncate_chars("hi", 5), "hi");
}

#[test]
fn truncate_chars_marks_cut_with_ellipsis() {
    assert_eq!(truncate_chars("hello", 4), "hell…");
    assert_eq!(truncate_chars("hello", 0), "…");
}

#[test]
fn truncate_chars_counts_characters_not_bytes() {
    assert_eq!(truncate_chars("привет", 6), "привет");
    assert_eq!(truncate_chars("привет", 3), "при…");
}

#[test]
fn backup_corrupt_file_renames_to_suffix() {
    let dir = TempDir::new("backup_corrupt");
    let path = dir.0.join("config.toml");
    std::fs::write(&path, b"not [valid toml").expect("запись битого конфига");

    backup_corrupt_file(&path, "toml.bak", &anyhow::anyhow!("ошибка разбора"))
        .expect("бэкап повреждённого конфига");

    assert!(!path.exists(), "битый конфиг убран с пути");
    assert_eq!(
        std::fs::read(path.with_extension("toml.bak")).expect("бэкап"),
        b"not [valid toml"
    );
}

#[test]
fn backup_corrupt_file_errors_when_rename_impossible() {
    let dir = TempDir::new("backup_corrupt_fail");
    let path = dir.0.join("config.json");
    std::fs::write(&path, b"broken").expect("запись битого конфига");
    std::fs::create_dir(path.with_extension("json.bak")).expect("занятый путь бэкапа");

    let result = backup_corrupt_file(&path, "json.bak", &anyhow::anyhow!("ошибка разбора"));

    assert!(
        result.is_err(),
        "переименование поверх директории должно падать"
    );
    assert!(path.exists(), "исходный файл остаётся на месте при сбое");
}

#[test]
fn equal_versions() {
    assert_eq!(compare_versions("1.20.5", "1.20.5"), Ordering::Equal);
    assert_eq!(compare_versions("1.21", "1.21.0"), Ordering::Equal);
}

#[test]
fn numeric_ordering() {
    assert_eq!(compare_versions("1.20.5", "1.20.4"), Ordering::Greater);
    assert_eq!(compare_versions("1.16.5", "1.20.5"), Ordering::Less);
    assert_eq!(compare_versions("21", "17"), Ordering::Greater);
    assert_eq!(compare_versions("2.1", "1.9.9"), Ordering::Greater);
}

#[test]
fn release_is_newer_than_pre_release() {
    assert_eq!(compare_versions("1.20.5-pre1", "1.20.5"), Ordering::Less);
    assert_eq!(compare_versions("1.20.5", "1.20.5-pre1"), Ordering::Greater);
    assert_eq!(compare_versions("1.20.5-rc1", "1.20.5"), Ordering::Less);
}

#[test]
fn pre_release_ordering() {
    assert_eq!(
        compare_versions("1.20.5-pre2", "1.20.5-pre1"),
        Ordering::Greater
    );
    assert_eq!(
        compare_versions("1.20.5-rc1", "1.20.5-pre1"),
        Ordering::Greater
    );
    assert_eq!(
        compare_versions("1.20.5-rc2", "1.20.5-rc1"),
        Ordering::Greater
    );
    assert_eq!(
        compare_versions("1.20.5-pre1", "1.20.5-pre1"),
        Ordering::Equal
    );
    assert_eq!(
        compare_versions("1.20.5-pre1", "1.20.4-rc2"),
        Ordering::Greater
    );
}

#[test]
fn pre_release_of_higher_base_wins() {
    assert_eq!(compare_versions("1.20.6-pre1", "1.20.5"), Ordering::Greater);
    assert_eq!(compare_versions("1.20.5-pre1", "1.20.4"), Ordering::Greater);
}

#[test]
fn longer_pre_release_wins() {
    assert_eq!(
        compare_versions("1.20.5-pre1-pre", "1.20.5-pre1"),
        Ordering::Greater
    );
}

#[test]
fn snapshot_like_suffixes_fall_back_to_string_compare() {
    assert_eq!(
        compare_versions("1.21.4-alpha.1", "1.21.4-beta.2"),
        Ordering::Less
    );
}

#[test]
fn forge_style_versions() {
    assert_eq!(compare_versions("1.20.1", "1.20.1"), Ordering::Equal);
    assert_eq!(compare_versions("47.2.0", "47.1.3"), Ordering::Greater);
}

#[test]
fn last_lines_returns_tail_without_trailing_blank_line() {
    assert_eq!(last_lines("1\n2\n3\n4", 2), "3\n4");
    assert_eq!(last_lines("1\n2", 5), "1\n2");
    assert_eq!(last_lines("a\r\nb\r\n", 1), "b");
    assert_eq!(last_lines("", 3), "");
    assert_eq!(last_lines("1\n2", 0), "");
}

#[test]
fn release_version_strips_pre_release_suffix() {
    assert_eq!(release_version("1.20.5-pre1"), "1.20.5");
    assert_eq!(release_version("1.20.5-rc1"), "1.20.5");
    assert_eq!(release_version("1.21.4"), "1.21.4");
    assert_eq!(release_version("23w41a"), "23w41a");
    assert_eq!(release_version(""), "");
}
