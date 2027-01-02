use crate::log_info;
use crate::utils::errors::LauncherError;
use anyhow::{anyhow, Result};
use std::env;
use std::env::consts;
use std::path::{Component, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn get_launcher_name() -> String {
    normalize_launcher_name(
        &env::var("LAUNCHER_NAME")
            .ok()
            .filter(|raw| !raw.trim().is_empty())
            .unwrap_or_else(|| "Limacina".to_string()),
    )
}

fn normalize_launcher_name(raw: &str) -> String {
    let mut chars = raw.chars();

    match chars.next() {
        Some(first) => {
            let rest: String = chars.collect();
            first.to_uppercase().to_string() + &rest.to_lowercase()
        }
        None => String::new(),
    }
}

pub fn get_default_project_name() -> String {
    env::var("LAUNCHER_PROJECT_NAME")
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub fn default_server_url() -> Option<String> {
    option_env!("LAUNCHER_SERVER_URL")
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(str::to_string)
}

pub fn is_offline_build() -> bool {
    default_server_url().is_none()
}

pub fn normalize_server_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        log_info!("Адрес без схемы, используется https: {}", trimmed);
        format!("https://{}", trimmed)
    }
}

fn is_drive_letter(component: &str) -> bool {
    let bytes = component.as_bytes();
    bytes.len() == 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic()
}

pub fn is_safe_relative_path(key: &str) -> bool {
    let normalized = PathBuf::from(key.replace('\\', "/"));
    if normalized.is_absolute() {
        return false;
    }
    !normalized.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) || c.as_os_str().to_str().is_some_and(is_drive_letter)
    })
}

pub fn path_from_mixed_separators(raw: &str) -> PathBuf {
    PathBuf::from(raw.replace('/', std::path::MAIN_SEPARATOR_STR))
}

pub fn ensure_safe_relative_path(value: &str, what: &str) -> Result<()> {
    if is_safe_relative_path(value) {
        return Ok(());
    }
    Err(LauncherError::InvalidInput(format!("Некорректное значение {what}: {value}")).into())
}

const FOLDER_NAME_MAX_CHARS: usize = 64;
const RESERVED_FOLDER_NAME_CHARS: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

pub fn is_valid_folder_name(name: &str) -> bool {
    let single_segment = !name.is_empty() && name != "." && name != "..";
    let invalid_chars = name.contains(RESERVED_FOLDER_NAME_CHARS);
    let too_long = name.chars().count() > FOLDER_NAME_MAX_CHARS;
    single_segment && !invalid_chars && !too_long && is_safe_relative_path(name)
}

pub fn ensure_https_url(
    url: &str,
    parse_error: impl FnOnce(&str, String) -> anyhow::Error,
    scheme_error: impl FnOnce(&str) -> anyhow::Error,
) -> Result<()> {
    let parsed = reqwest::Url::parse(url).map_err(|e| parse_error(url, e.to_string()))?;
    if parsed.scheme() != "https" {
        return Err(scheme_error(url));
    }
    Ok(())
}

pub fn ensure_safe_project_name(project_name: &str) -> Result<()> {
    if !is_safe_relative_path(project_name) {
        return Err(LauncherError::InvalidInput(format!(
            "Некорректное имя проекта: {project_name}"
        ))
        .into());
    }
    Ok(())
}

pub fn canonicalize_parent_path(raw: &str) -> Result<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LauncherError::InvalidInput(
            "Не указана папка для установки лаунчера".to_string(),
        )
        .into());
    }
    let path = path_from_mixed_separators(trimmed);
    if !path.is_absolute() {
        return Err(LauncherError::InvalidInput(format!(
            "Путь к папке лаунчера должен быть абсолютным: {trimmed}"
        ))
        .into());
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(LauncherError::InvalidInput(format!(
            "Путь к папке лаунчера не должен содержать \"..\": {trimmed}"
        ))
        .into());
    }
    let (existing, missing) = split_existing_ancestor(path);
    if existing.as_os_str().is_empty() {
        return Ok(missing
            .iter()
            .rev()
            .fold(existing, |acc, part| acc.join(part)));
    }
    let canonical = std::fs::canonicalize(&existing).map_err(|e| {
        LauncherError::DiskIo(format!(
            "Не удалось определить папку лаунчера {:?}: {}",
            existing, e
        ))
    })?;
    Ok(missing
        .iter()
        .rev()
        .fold(strip_verbatim_prefix(canonical), |acc, part| acc.join(part)))
}

fn split_existing_ancestor(path: PathBuf) -> (PathBuf, Vec<std::ffi::OsString>) {
    let mut existing = path;
    let mut missing = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(std::ffi::OsString::from) else {
            break;
        };
        let Some(parent) = existing.parent().map(PathBuf::from) else {
            break;
        };
        if parent == existing {
            break;
        }
        missing.push(name);
        existing = parent;
    }
    (existing, missing)
}

#[cfg(target_os = "windows")]
pub(crate) fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let text = path.as_os_str().to_string_lossy();
    if let Some(stripped) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{stripped}"))
    } else if let Some(stripped) = text.strip_prefix(r"\\?\") {
        PathBuf::from(stripped.to_string())
    } else {
        path
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    path
}

pub fn project_dir(project: &str, wrap: fn(String) -> LauncherError) -> Result<PathBuf> {
    launcher_path(Some(project)).map_err(|e| {
        wrap(format!(
            "Не удалось определить путь к файлам проекта: {e:#}"
        ))
        .into()
    })
}

pub fn launcher_path(project: Option<&str>) -> Result<PathBuf> {
    let base_path = crate::state::launcher_config::LauncherConfig::resolved_launcher_path();

    let result = match project {
        Some(dir) => base_path.join("project").join(dir),
        _ => base_path,
    };

    Ok(result)
}

pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
}

pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn get_home_dir() -> Result<PathBuf> {
    env::home_dir()
        .ok_or(LauncherError::DiskIo("Не найдена домашняя директория".to_string()).into())
}

pub fn get_current_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

pub fn get_arch() -> Result<&'static str> {
    match consts::ARCH {
        "x86_64" | "aarch64" => Ok(consts::ARCH),
        other => Err(LauncherError::GameDownload(format!(
            "Неподдерживаемая архитектура процессора: {other}"
        ))
        .into()),
    }
}

pub fn get_arch_label() -> &'static str {
    consts::ARCH
}

pub fn available_cpu_cores() -> Result<u16> {
    let cores = std::thread::available_parallelism()
        .map_err(|e| anyhow!("Не удалось определить число логических ядер CPU: {e}"))?
        .get();
    Ok(cores.min(usize::from(u16::MAX)) as u16)
}

#[cfg(test)]
mod tests;
