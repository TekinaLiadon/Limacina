use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use anyhow::Result;

use crate::utils::env_info::launcher_path;
use crate::utils::errors::LauncherError;

#[derive(Default)]
struct PathAccessStore {
    files: HashSet<PathBuf>,
    directories: HashSet<PathBuf>,
}

fn store() -> &'static Mutex<PathAccessStore> {
    static STORE: OnceLock<Mutex<PathAccessStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(PathAccessStore::default()))
}

fn lock_store() -> MutexGuard<'static, PathAccessStore> {
    store().lock().unwrap_or_else(|e| e.into_inner())
}

fn managed_root() -> Option<PathBuf> {
    let root = launcher_path(None).ok()?;
    Some(std::fs::canonicalize(&root).unwrap_or(root))
}

fn is_within(canonical: &Path, root: &Path) -> bool {
    canonical.starts_with(root)
}

fn reject_path(path: &Path, reason: &str) -> anyhow::Error {
    LauncherError::InvalidInput(format!("{reason}: {:?}", path)).into()
}

pub fn approve_selected_file(path: &Path) -> Result<PathBuf> {
    let canonical = std::fs::canonicalize(path)
        .map_err(|e| reject_path(path, &format!("Выбранный файл недоступен ({e})")))?;
    let metadata = std::fs::metadata(&canonical)
        .map_err(|e| reject_path(path, &format!("Выбранный файл недоступен ({e})")))?;
    if !metadata.is_file() {
        return Err(reject_path(path, "Выбранный путь не является файлом"));
    }
    lock_store().files.insert(canonical.clone());
    Ok(canonical)
}

pub fn approve_selected_directory(path: &Path) -> Result<PathBuf> {
    let canonical = std::fs::canonicalize(path)
        .map_err(|e| reject_path(path, &format!("Выбранная папка недоступна ({e})")))?;
    let metadata = std::fs::metadata(&canonical)
        .map_err(|e| reject_path(path, &format!("Выбранная папка недоступна ({e})")))?;
    if !metadata.is_dir() {
        return Err(reject_path(path, "Выбранный путь не является папкой"));
    }
    lock_store().directories.insert(canonical.clone());
    Ok(canonical)
}

pub fn approve_dropped_paths(paths: &[PathBuf]) {
    for path in paths {
        if approve_selected_file(path).is_err() {
            continue;
        }
    }
}

fn allowed_file_canonical(canonical: &Path) -> bool {
    let (files_match, directories_match) = {
        let guard = lock_store();
        (
            guard.files.contains(canonical),
            guard
                .directories
                .iter()
                .any(|root| is_within(canonical, root)),
        )
    };
    if files_match || directories_match {
        return true;
    }
    managed_root().is_some_and(|root| is_within(canonical, &root))
}

fn allowed_directory_canonical(canonical: &Path) -> bool {
    let directories_match = lock_store()
        .directories
        .iter()
        .any(|root| is_within(canonical, root));
    if directories_match {
        return true;
    }
    managed_root().is_some_and(|root| is_within(canonical, &root))
}

pub fn resolve_selected_file(path: &str) -> Result<PathBuf> {
    let raw = Path::new(path);
    if !raw.is_absolute() {
        return Err(reject_path(raw, "Путь к файлу должен быть абсолютным"));
    }
    let canonical = std::fs::canonicalize(raw).map_err(|e| {
        reject_path(
            raw,
            &format!("Файл вне разрешённых каталогов или недоступен ({e})"),
        )
    })?;
    if !allowed_file_canonical(&canonical) {
        return Err(reject_path(raw, "Файл вне разрешённых каталогов"));
    }
    Ok(canonical)
}

pub fn resolve_selected_directory(path: &str) -> Result<PathBuf> {
    let raw = Path::new(path);
    if !raw.is_absolute() {
        return Err(reject_path(raw, "Путь к папке должен быть абсолютным"));
    }
    let canonical = std::fs::canonicalize(raw).map_err(|e| {
        reject_path(
            raw,
            &format!("Папка вне разрешённых каталогов или недоступна ({e})"),
        )
    })?;
    if !allowed_directory_canonical(&canonical) {
        return Err(reject_path(raw, "Папка вне разрешённых каталогов"));
    }
    Ok(canonical)
}

pub fn resolve_selected_executable(directory: &Path, executable: &Path) -> Result<PathBuf> {
    let canonical_dir = std::fs::canonicalize(directory)
        .map_err(|e| reject_path(directory, &format!("Папка Java недоступна ({e})")))?;
    let canonical = std::fs::canonicalize(executable).map_err(|e| {
        reject_path(
            executable,
            &format!("Исполняемый файл Java недоступен ({e})"),
        )
    })?;
    if !is_within(&canonical, &canonical_dir) {
        return Err(reject_path(
            executable,
            "Исполняемый файл Java вне выбранной папки",
        ));
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::{
        approve_selected_directory, approve_selected_file, resolve_selected_directory,
        resolve_selected_executable, resolve_selected_file,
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

        resolve_selected_file(&inside.to_string_lossy())
            .expect("файл в каталоге лаунчера разрешён");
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
}
