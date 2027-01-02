use super::{
    approve_selected, approve_selected_directory, approve_selected_file, resolve_selected,
    resolve_selected_directory, resolve_selected_executable, resolve_selected_file, SelectedKind,
};
use crate::test_support::{LauncherDirGuard, TempDir};
use crate::utils::errors::LauncherError;

fn assert_invalid_input<T>(result: anyhow::Result<T>, label: &str) {
    let error = result.err().expect(label);
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидался InvalidInput: {error:#}"
    );
}

#[test]
fn approve_selected_rejects_path_of_wrong_kind() {
    let dir = TempDir::new("path_access_wrong_kind");
    let file = dir.0.join("skin.png");
    std::fs::write(&file, b"png").expect("запись файла");

    let file_as_directory =
        approve_selected(&file, SelectedKind::Directory).expect_err("файл не одобряется как папка");
    assert!(
        file_as_directory
            .to_string()
            .starts_with("Выбранный путь не является папкой:"),
        "неожиданный текст ошибки: {file_as_directory}"
    );

    let directory_as_file =
        approve_selected(&dir.0, SelectedKind::File).expect_err("папка не одобряется как файл");
    assert!(
        directory_as_file
            .to_string()
            .starts_with("Выбранный путь не является файлом:"),
        "неожиданный текст ошибки: {directory_as_file}"
    );
}

#[test]
fn approve_selected_reports_missing_path_by_kind() {
    let dir = TempDir::new("path_access_approve_missing");
    let missing_file = dir.0.join("missing.png");
    let missing_directory = dir.0.join("missing_dir");

    let file_error =
        approve_selected(&missing_file, SelectedKind::File).expect_err("отсутствующий файл");
    assert!(
        file_error
            .to_string()
            .starts_with("Выбранный файл недоступен ("),
        "неожиданный текст ошибки: {file_error}"
    );

    let directory_error = approve_selected(&missing_directory, SelectedKind::Directory)
        .expect_err("отсутствующая папка");
    assert!(
        directory_error
            .to_string()
            .starts_with("Выбранная папка недоступна ("),
        "неожиданный текст ошибки: {directory_error}"
    );
}

#[test]
fn resolve_selected_rejects_relative_path_by_kind() {
    let file_error =
        resolve_selected("skin.png", SelectedKind::File).expect_err("относительный путь файла");
    assert_eq!(
        file_error.to_string(),
        "Путь к файлу должен быть абсолютным: \"skin.png\""
    );

    let directory_error =
        resolve_selected("folder", SelectedKind::Directory).expect_err("относительный путь папки");
    assert_eq!(
        directory_error.to_string(),
        "Путь к папке должен быть абсолютным: \"folder\""
    );
}

#[test]
fn resolve_selected_reports_missing_and_unapproved_path_by_kind() {
    let dir = TempDir::new("path_access_resolve_errors");
    let missing = dir.0.join("missing");

    let missing_file = resolve_selected(&missing.to_string_lossy(), SelectedKind::File)
        .expect_err("отсутствующий файл");
    assert!(
        missing_file
            .to_string()
            .starts_with("Файл вне разрешённых каталогов или недоступен ("),
        "неожиданный текст ошибки: {missing_file}"
    );

    let missing_directory = resolve_selected(&missing.to_string_lossy(), SelectedKind::Directory)
        .expect_err("отсутствующая папка");
    assert!(
        missing_directory
            .to_string()
            .starts_with("Папка вне разрешённых каталогов или недоступна ("),
        "неожиданный текст ошибки: {missing_directory}"
    );

    let existing = dir.0.join("skin.png");
    std::fs::write(&existing, b"png").expect("запись файла");

    let unapproved_file = resolve_selected(&existing.to_string_lossy(), SelectedKind::File)
        .expect_err("неодобренный файл");
    assert!(
        unapproved_file
            .to_string()
            .starts_with("Файл вне разрешённых каталогов:"),
        "неожиданный текст ошибки: {unapproved_file}"
    );

    let unapproved_directory = resolve_selected(&dir.0.to_string_lossy(), SelectedKind::Directory)
        .expect_err("неодобренная папка");
    assert!(
        unapproved_directory
            .to_string()
            .starts_with("Папка вне разрешённых каталогов:"),
        "неожиданный текст ошибки: {unapproved_directory}"
    );
}

#[test]
fn resolve_selected_directory_allows_path_inside_approved_directory() {
    let dir = TempDir::new("path_access_directory_scope");
    let allowed = dir.0.join("allowed");
    let outside = dir.0.join("outside");
    let nested = allowed.join("nested");
    std::fs::create_dir_all(&nested).expect("вложенная папка");
    std::fs::create_dir_all(&outside).expect("папка outside");
    approve_selected(&allowed, SelectedKind::Directory).expect("одобрение папки");

    let resolved = resolve_selected(&nested.to_string_lossy(), SelectedKind::Directory)
        .expect("вложенная папка разрешена");
    assert_eq!(
        resolved,
        std::fs::canonicalize(&nested).expect("канонический путь")
    );
    assert_invalid_input(
        resolve_selected(&outside.to_string_lossy(), SelectedKind::Directory),
        "папка вне одобренной должна отклоняться",
    );
}

#[test]
fn unapproved_file_is_rejected() {
    let dir = TempDir::new("path_access_unapproved_file");
    let path = dir.0.join("skin.png");
    std::fs::write(&path, b"png").expect("запись файла");

    assert_invalid_input(
        resolve_selected_file(&path.to_string_lossy()),
        "неодобренный файл должен отклоняться",
    );
}

#[test]
fn approved_file_is_resolved() {
    let dir = TempDir::new("path_access_approved_file");
    let path = dir.0.join("skin.png");
    std::fs::write(&path, b"png").expect("запись файла");
    approve_selected_file(&path).expect("одобрение файла");

    let resolved = resolve_selected_file(&path.to_string_lossy()).expect("одобренный файл");

    assert_eq!(
        resolved,
        std::fs::canonicalize(&path).expect("канонический путь")
    );
}

#[test]
fn relative_path_is_rejected() {
    assert_invalid_input(
        resolve_selected_file("skin.png"),
        "относительный путь должен отклоняться",
    );
}

#[test]
fn approved_directory_allows_file_inside_and_rejects_sibling() {
    let dir = TempDir::new("path_access_dir_root");
    let allowed = dir.0.join("allowed");
    let outside = dir.0.join("outside");
    std::fs::create_dir_all(&allowed).expect("папка allowed");
    std::fs::create_dir_all(&outside).expect("папка outside");
    let inside_file = allowed.join("skin.png");
    let outside_file = outside.join("skin.png");
    std::fs::write(&inside_file, b"inside").expect("файл внутри");
    std::fs::write(&outside_file, b"outside").expect("файл снаружи");
    approve_selected_directory(&allowed).expect("одобрение папки");

    resolve_selected_file(&inside_file.to_string_lossy())
        .expect("файл внутри одобренной папки разрешён");
    assert_invalid_input(
        resolve_selected_file(&outside_file.to_string_lossy()),
        "файл вне одобренной папки должен отклоняться",
    );
}

#[tokio::test]
async fn managed_launcher_dir_allows_files_and_rejects_outside() {
    let _guard = LauncherDirGuard::acquire("path_access_managed").await;
    let root = _guard.root();
    std::fs::create_dir_all(root.join("skins")).expect("папка скинов");
    let inside = root.join("skins").join("a.png");
    std::fs::write(&inside, b"png").expect("файл в лаунчере");
    let outside_dir = TempDir::new("path_access_managed_outside");
    let outside = outside_dir.0.join("b.png");
    std::fs::write(&outside, b"png").expect("файл вне лаунчера");

    resolve_selected_file(&inside.to_string_lossy()).expect("файл в каталоге лаунчера разрешён");
    assert_invalid_input(
        resolve_selected_file(&outside.to_string_lossy()),
        "файл вне каталога лаунчера должен отклоняться",
    );
}

#[cfg(unix)]
#[test]
fn symlink_inside_allowed_directory_pointing_outside_is_rejected() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new("path_access_symlink");
    let allowed = dir.0.join("allowed");
    let outside = dir.0.join("outside");
    std::fs::create_dir_all(&allowed).expect("папка allowed");
    std::fs::create_dir_all(&outside).expect("папка outside");
    let secret = outside.join("secret.png");
    std::fs::write(&secret, b"secret").expect("внешний файл");
    let link = allowed.join("link.png");
    symlink(&secret, &link).expect("симлинк");
    approve_selected_directory(&allowed).expect("одобрение папки");

    assert_invalid_input(
        resolve_selected_file(&link.to_string_lossy()),
        "симлинк наружу должен отклоняться после канонизации",
    );
}

#[cfg(unix)]
#[test]
fn symlinked_directory_escaping_approved_root_is_rejected() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new("path_access_symlink_dir");
    let allowed = dir.0.join("allowed");
    let outside = dir.0.join("outside");
    std::fs::create_dir_all(&allowed).expect("папка allowed");
    std::fs::create_dir_all(&outside).expect("папка outside");
    let link = allowed.join("java-link");
    symlink(&outside, &link).expect("симлинк папки");
    approve_selected_directory(&allowed).expect("одобрение папки");

    assert_invalid_input(
        resolve_selected_directory(&link.to_string_lossy()),
        "симлинк папки наружу должен отклоняться",
    );
}

#[test]
fn unapproved_directory_is_rejected() {
    let dir = TempDir::new("path_access_unapproved_dir");

    assert_invalid_input(
        resolve_selected_directory(&dir.0.to_string_lossy()),
        "неодобренная папка должна отклоняться",
    );
}

#[cfg(unix)]
#[test]
fn executable_symlink_escaping_selected_directory_is_rejected() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new("path_access_exec_symlink");
    let selected = dir.0.join("jdk");
    let outside = dir.0.join("outside");
    std::fs::create_dir_all(selected.join("bin")).expect("bin");
    std::fs::create_dir_all(&outside).expect("outside");
    let real_java = outside.join("java");
    std::fs::write(&real_java, b"#!/bin/sh\n").expect("внешний java");
    let link = selected.join("bin").join("java");
    symlink(&real_java, &link).expect("симлинк java");

    assert_invalid_input(
        resolve_selected_executable(&selected, &link),
        "исполняемый файл-симлинк наружу должен отклоняться",
    );
}
