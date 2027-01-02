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

#[derive(Clone, Copy)]
enum SelectedKind {
    File,
    Directory,
}

impl SelectedKind {
    fn approved(self) -> &'static str {
        match self {
            Self::File => "Выбранный файл",
            Self::Directory => "Выбранная папка",
        }
    }

    fn subject(self) -> &'static str {
        match self {
            Self::File => "Файл",
            Self::Directory => "Папка",
        }
    }

    fn dative(self) -> &'static str {
        match self {
            Self::File => "файлу",
            Self::Directory => "папке",
        }
    }

    fn instrumental(self) -> &'static str {
        match self {
            Self::File => "файлом",
            Self::Directory => "папкой",
        }
    }

    fn unavailable(self) -> &'static str {
        match self {
            Self::File => "недоступен",
            Self::Directory => "недоступна",
        }
    }

    fn matches_metadata(self, metadata: &std::fs::Metadata) -> bool {
        match self {
            Self::File => metadata.is_file(),
            Self::Directory => metadata.is_dir(),
        }
    }

    fn store_mut(self, store: &mut PathAccessStore) -> &mut HashSet<PathBuf> {
        match self {
            Self::File => &mut store.files,
            Self::Directory => &mut store.directories,
        }
    }
}

fn approve_selected(path: &Path, kind: SelectedKind) -> Result<PathBuf> {
    let unavailable = |e: std::io::Error| {
        reject_path(
            path,
            &format!("{} {} ({e})", kind.approved(), kind.unavailable()),
        )
    };
    let canonical = std::fs::canonicalize(path).map_err(unavailable)?;
    let metadata = std::fs::metadata(&canonical).map_err(unavailable)?;
    if !kind.matches_metadata(&metadata) {
        return Err(reject_path(
            path,
            &format!("Выбранный путь не является {}", kind.instrumental()),
        ));
    }
    kind.store_mut(&mut lock_store()).insert(canonical.clone());
    Ok(canonical)
}

pub fn approve_selected_file(path: &Path) -> Result<PathBuf> {
    approve_selected(path, SelectedKind::File)
}

pub fn approve_selected_directory(path: &Path) -> Result<PathBuf> {
    approve_selected(path, SelectedKind::Directory)
}

pub fn approve_dropped_paths(paths: &[PathBuf]) {
    for path in paths {
        if approve_selected_file(path).is_err() {
            continue;
        }
    }
}

fn allowed_canonical(canonical: &Path, kind: SelectedKind) -> bool {
    let allowed = {
        let guard = lock_store();
        let directories_match = guard
            .directories
            .iter()
            .any(|root| is_within(canonical, root));
        let files_match = matches!(kind, SelectedKind::File) && guard.files.contains(canonical);
        files_match || directories_match
    };
    if allowed {
        return true;
    }
    managed_root().is_some_and(|root| is_within(canonical, &root))
}

fn resolve_selected(path: &str, kind: SelectedKind) -> Result<PathBuf> {
    let raw = Path::new(path);
    if !raw.is_absolute() {
        return Err(reject_path(
            raw,
            &format!("Путь к {} должен быть абсолютным", kind.dative()),
        ));
    }
    let canonical = std::fs::canonicalize(raw).map_err(|e| {
        reject_path(
            raw,
            &format!(
                "{} вне разрешённых каталогов или {} ({e})",
                kind.subject(),
                kind.unavailable()
            ),
        )
    })?;
    if !allowed_canonical(&canonical, kind) {
        return Err(reject_path(
            raw,
            &format!("{} вне разрешённых каталогов", kind.subject()),
        ));
    }
    Ok(canonical)
}

pub fn resolve_selected_file(path: &str) -> Result<PathBuf> {
    resolve_selected(path, SelectedKind::File)
}

pub fn resolve_selected_directory(path: &str) -> Result<PathBuf> {
    resolve_selected(path, SelectedKind::Directory)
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
mod tests;
