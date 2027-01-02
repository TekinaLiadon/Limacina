pub mod allowlisted_read;
pub mod bandwidth;
pub mod desktop_entry;
pub mod disk_space;
pub mod download_file;
pub mod env_info;
pub mod errors;
pub mod file_logger;
pub mod fs_ops;
pub mod hex;
pub mod http;
pub mod install_id;
pub mod install_manifest;
pub mod integrity;
pub mod ipc_headers;
pub mod java;
pub mod launcher_rate_limit;
pub mod logger_utils;
pub mod path_access;
pub mod semaphore;
pub mod step_events;
pub mod tauri_err;
pub mod winreg;
pub mod zip;

use anyhow::{Context, Result};
use std::cmp::Ordering;
use std::path::Path;

use crate::log_err;
use crate::utils::errors::LauncherError;

pub async fn blocking<T, F>(error_context: &str, task: F) -> Result<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .context(error_context.to_string())
}

pub fn truncate_chars(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let cut: String = text.chars().take(limit).collect();
    format!("{cut}…")
}

pub fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(n);
    lines[start..].join("\n")
}

pub fn backup_corrupt_file(path: &Path, suffix: &str, error: &anyhow::Error) -> Result<()> {
    let backup_path = path.with_extension(suffix);
    log_err!(
        "{}: {:?} -> {:?} ({})",
        LauncherError::ConfigCorrupt,
        path,
        backup_path,
        error
    );
    std::fs::rename(path, &backup_path).with_context(|| {
        format!(
            "Не удалось сохранить бэкап повреждённого конфига {:?}",
            backup_path
        )
    })
}

pub fn release_version(mc_version: &str) -> &str {
    mc_version.split('-').next().unwrap_or(mc_version)
}

fn split_numeric_part(version: &str) -> Vec<u32> {
    release_version(version)
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<u32>().ok())
        .collect()
}

fn split_pre_release_part(version: &str) -> Vec<String> {
    match version.split_once('-') {
        Some((_, pre)) => pre
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect(),
        None => Vec::new(),
    }
}

fn compare_pre_release_tags(a: &str, b: &str) -> Ordering {
    let pre_order = |tag: &str| -> u8 {
        if tag.starts_with("pre") {
            0
        } else if tag.starts_with("rc") {
            1
        } else {
            2
        }
    };
    let (pa, pb) = (pre_order(a), pre_order(b));
    if pa != pb {
        return pa.cmp(&pb);
    }
    let version_of = |tag: &str| {
        tag.trim_start_matches(|c: char| !c.is_ascii_digit())
            .parse::<u32>()
            .unwrap_or(0)
    };
    let (va, vb) = (version_of(a), version_of(b));
    if va != vb {
        return va.cmp(&vb);
    }
    a.cmp(b)
}

pub fn compare_versions(v1: &str, v2: &str) -> Ordering {
    let (base1, pre1) = (split_numeric_part(v1), split_pre_release_part(v1));
    let (base2, pre2) = (split_numeric_part(v2), split_pre_release_part(v2));

    let max_len = std::cmp::max(base1.len(), base2.len());
    for i in 0..max_len {
        let n1 = base1.get(i).copied().unwrap_or(0);
        let n2 = base2.get(i).copied().unwrap_or(0);
        if n1 != n2 {
            return n1.cmp(&n2);
        }
    }

    if pre1.is_empty() && pre2.is_empty() {
        return Ordering::Equal;
    }
    if pre1.is_empty() {
        return Ordering::Greater;
    }
    if pre2.is_empty() {
        return Ordering::Less;
    }

    let max_pre = std::cmp::max(pre1.len(), pre2.len());
    for i in 0..max_pre {
        match (pre1.get(i), pre2.get(i)) {
            (Some(a), Some(b)) => {
                let ord = compare_pre_release_tags(a, b);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(_), None) => return Ordering::Greater,
            (None, Some(_)) => return Ordering::Less,
            (None, None) => {}
        }
    }

    Ordering::Equal
}

pub fn get_classpath_separator() -> &'static str {
    if cfg!(windows) {
        ";"
    } else {
        ":"
    }
}

#[cfg(test)]
mod tests;
