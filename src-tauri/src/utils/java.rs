use anyhow::Result;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::utils::errors::LauncherError;

pub fn find_java(java_path: Option<String>) -> Result<PathBuf> {
    if let Some(java_path_str) = java_path {
        let path = PathBuf::from(&java_path_str);
        return Ok(path);
    }

    if let Ok(java_home) = env::var("JAVA_HOME") {
        let java_bin = if cfg!(target_os = "windows") {
            "java.exe"
        } else {
            "java"
        };
        let java_path = PathBuf::from(java_home).join("bin").join(java_bin);
        if java_path.exists() {
            return Ok(java_path);
        }
    }

    #[cfg(not(target_os = "windows"))]
    if let Ok(output) = Command::new("which").arg("java").output() {
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path.is_empty() {
                return Ok(PathBuf::from(path));
            }
        }
    }

    #[cfg(target_os = "windows")]
    if let Ok(output) = Command::new("where").arg("java").output() {
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !path.is_empty() {
                return Ok(PathBuf::from(path));
            }
        }
    }

    Err(LauncherError::Java(
        "Java не найдена в системе: установите её в настройках лаунчера или выберите папку с Java вручную".to_string(),
    )
    .into())
}

pub(crate) fn extract_java_major(output: &str) -> Option<u32> {
    let start = output.find('"')? + 1;
    let rest = &output[start..];
    let end = rest.find('"')?;
    let version = rest[..end].trim();
    let mut parts = version.split('.');
    let first = parts.next()?.trim();
    if first == "1" {
        parts.next()?.trim().parse().ok()
    } else {
        first.parse().ok()
    }
}

pub async fn probe_java_major(java: &Path) -> Option<u32> {
    let output = tokio::process::Command::new(java)
        .arg("-version")
        .output()
        .await
        .ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    extract_java_major(&text)
}

pub fn repair_java_path(path: &Path) -> Option<PathBuf> {
    let position = path
        .components()
        .position(|c| c.as_os_str().to_str() == Some("java"))?;
    let tail: PathBuf = path.components().skip(position).collect();
    if tail.as_path() == Path::new("java") {
        return None;
    }
    let candidate =
        crate::state::launcher_config::LauncherConfig::resolved_launcher_path().join(tail);
    candidate.is_file().then_some(candidate)
}

#[cfg(test)]
mod tests;
