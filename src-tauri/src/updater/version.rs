use anyhow::Result;
use serde::Deserialize;

use crate::utils::compare_versions;
use crate::utils::env_info::{default_server_url, get_arch, get_current_os};
use crate::utils::errors::LauncherError;
use crate::utils::http::with_launcher_id;

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct UpdateInfo {
    pub version: String,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct UpdateRelease {
    pub version: String,
    pub platforms: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ReleasesResponse {
    releases: Vec<UpdateRelease>,
}

fn arch_matches(server_arch: &str, local_arch: &str) -> bool {
    match (server_arch, local_arch) {
        ("x64" | "x86_64", "x64" | "x86_64") => true,
        (a, b) => a == b,
    }
}

pub fn platform_key_matches(key: &str, os: &str, arch: &str) -> bool {
    let Some((key_os, key_rest)) = key.split_once('-') else {
        return false;
    };
    let key_arch = match key_rest.split_once('-') {
        Some((arch, _installer)) => arch,
        None => key_rest,
    };
    let os_matches = match (key_os, os) {
        ("darwin", "osx") => true,
        (a, b) => a == b,
    };
    os_matches && arch_matches(key_arch, arch)
}

pub async fn get_launcher_versions_for_platform() -> Result<Vec<UpdateRelease>> {
    let server_url = default_server_url().ok_or(LauncherError::UpdateServerMissing)?;
    fetch_platform_releases(&server_url).await
}

async fn fetch_platform_releases(server_url: &str) -> Result<Vec<UpdateRelease>> {
    let mut releases = fetch_releases(server_url).await?;
    retain_current_platform(&mut releases)?;
    Ok(releases)
}

async fn fetch_releases(server_url: &str) -> Result<Vec<UpdateRelease>> {
    let url = format!("{server_url}/v1/launcher/update/releases");

    let resp = crate::utils::http::send_launcher_server(with_launcher_id(
        crate::utils::http::http_client().get(&url),
    ))
    .await
    .map_err(|_| LauncherError::Update("Не удалось подключиться к серверу обновлений".to_string()))?
    .error_for_status()
    .map_err(|e| {
        LauncherError::Update(format!(
            "Сервер вернул ошибку при получении списка версий: {}",
            e.status()
                .map(|status| status.as_str().to_string())
                .unwrap_or_else(|| "нет ответа".to_string())
        ))
    })?;

    let data: ReleasesResponse = resp
        .json()
        .await
        .map_err(|_| LauncherError::Update("Не удалось распарсить список версий".to_string()))?;

    Ok(data.releases)
}

pub fn retain_current_platform(releases: &mut Vec<UpdateRelease>) -> Result<()> {
    let os = get_current_os();
    let arch = get_arch()?;
    releases.retain(|release| {
        release
            .platforms
            .iter()
            .any(|key| platform_key_matches(key, os, arch))
    });
    Ok(())
}

pub fn is_timeout_error(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<reqwest::Error>()
            .is_some_and(|e| e.is_timeout())
    })
}

pub fn compare_with_current(remote: &str, current: &str) -> bool {
    compare_versions(remote, current) == std::cmp::Ordering::Greater
}

#[cfg(test)]
mod tests;
