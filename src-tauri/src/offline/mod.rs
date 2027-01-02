use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::utils::errors::LauncherError;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use tokio::fs;

use crate::utils::blocking;
use crate::utils::download_file::{download_file, file_sha256, write_atomic};
use crate::utils::env_info::launcher_path;
use crate::{log_err, log_info};

mod launch;
mod server;

pub use launch::AuthlibLaunch;
use server::SkinServer;

const AUTHLIB_LATEST_URL: &str = "https://authlib-injector.yushi.moe/artifact/latest.json";
const AUTHLIB_LATEST_TTL: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Deserialize)]
struct AuthlibLatest {
    version: String,
    download_url: String,
    checksums: AuthlibChecksums,
}

#[derive(Deserialize)]
struct AuthlibChecksums {
    sha256: String,
}

pub fn offline_skin_paths(project_name: &str) -> Result<(PathBuf, PathBuf)> {
    if project_name.trim().is_empty() {
        bail!(LauncherError::ProjectNotSelected);
    }
    let cache_dir = launcher_path(Some(project_name))?.join("profile_skins");
    Ok((
        cache_dir.join("offline_skin.png"),
        cache_dir.join("offline_skin.json"),
    ))
}

pub fn parse_offline_skin_model(bytes: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    value
        .get("model")
        .and_then(|m| m.as_str())
        .filter(|m| *m == "slim" || *m == "classic")
        .map(|m| m.to_string())
}

pub async fn delete_offline_skin_files(project_name: &str) -> Result<()> {
    let (png_path, meta_path) = offline_skin_paths(project_name)?;
    blocking(
        "Не удалось удалить локальный скин",
        move || {
            let _ = std::fs::remove_file(&png_path);
            let _ = std::fs::remove_file(&meta_path);
        },
    )
    .await
}

async fn start_offline_skin_server(
    project_name: &str,
    username: &str,
    uuid: &str,
) -> Result<Option<SkinServer>> {
    let skin = read_offline_skin(project_name).await?;
    let game_dir = launcher_path(Some(project_name))?;
    let jar = match resolve_launch_jar(&game_dir).await {
        Ok(jar) => jar,
        Err(e) => {
            log_err!(
                "Офлайн-запуск: не удалось подготовить authlib-injector ({}), мультиплеер и скин могут быть недоступны",
                e
            );
            return Ok(None);
        }
    };
    log_info!("authlib-injector готов: {}", jar.display());

    let server = SkinServer::start(skin, uuid.to_string(), username.to_string())?;
    log_info!("Локальный authlib-шим: {}", server.url());
    Ok(Some(server))
}

async fn read_offline_skin(project_name: &str) -> Result<Option<(Vec<u8>, Option<String>)>> {
    let (png_path, meta_path) = offline_skin_paths(project_name)?;
    blocking(
        "Не удалось прочитать локальный скин",
        move || -> Result<Option<(Vec<u8>, Option<String>)>> {
            let bytes = match std::fs::read(&png_path) {
                Ok(bytes) if !bytes.is_empty() => bytes,
                Ok(_) => return Ok(None),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => bail!("Не удалось прочитать {:?}: {}", png_path, e),
            };
            let model = std::fs::read(&meta_path)
                .ok()
                .and_then(|meta| parse_offline_skin_model(&meta));
            Ok(Some((bytes, model)))
        },
    )
    .await?
}

async fn resolve_launch_jar(game_dir: &Path) -> Result<PathBuf> {
    resolve_launch_jar_from(game_dir, AUTHLIB_LATEST_URL).await
}

async fn resolve_launch_jar_from(game_dir: &Path, latest_url: &str) -> Result<PathBuf> {
    let jar_path = game_dir.join("authlib-injector.jar");
    let version_path = game_dir.join("authlib-injector.json");
    if jar_path.exists() && installed_authlib_version(version_path).await?.is_some() {
        let background_dir = game_dir.to_path_buf();
        let background_url = latest_url.to_string();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = ensure_authlib_jar_from(&background_dir, &background_url).await {
                log_err!("Фоновое обновление authlib-injector не удалось: {e}");
            }
        });
        return Ok(jar_path);
    }
    ensure_authlib_jar_from(game_dir, latest_url).await
}

async fn ensure_authlib_jar_from(game_dir: &Path, latest_url: &str) -> Result<PathBuf> {
    let jar_path = game_dir.join("authlib-injector.jar");
    let version_path = game_dir.join("authlib-injector.json");
    let scratch_path = authlib_scratch_path()?;

    let latest = match fetch_authlib_latest(latest_url, &scratch_path).await {
        Ok(latest) => latest,
        Err(e) => {
            if jar_path.exists() {
                log_err!(
                    "authlib-injector: манифест версии недоступен ({}), используется скачанный jar",
                    e
                );
                return Ok(jar_path);
            }
            return Err(e.context("Не удалось скачать манифест authlib-injector"));
        }
    };

    if jar_path.exists() {
        let installed_version = installed_authlib_version(version_path.clone()).await?;
        if installed_version.as_deref() == Some(latest.version.as_str()) {
            return Ok(jar_path);
        }
        log_info!(
            "Обновление authlib-injector: {} -> {}",
            installed_version.unwrap_or_default(),
            latest.version
        );
    } else {
        log_info!("Скачивание authlib-injector {}...", latest.version);
    }

    let staging_path = jar_path.with_extension("part");
    let _ = fs::remove_file(&staging_path).await;
    download_file(&latest.download_url, &staging_path)
        .await
        .map_err(|e| {
            if LauncherError::is_cancelled_error(&e) {
                e
            } else {
                e.context("Не удалось скачать authlib-injector.jar")
            }
        })?;

    let expected_sha = latest.checksums.sha256.clone();
    let actual_sha = file_sha256(&staging_path)
        .await
        .context("Не удалось проверить authlib-injector.jar")?;
    if !actual_sha.eq_ignore_ascii_case(&expected_sha) {
        let _ = fs::remove_file(&staging_path).await;
        bail!("Контрольная сумма authlib-injector.jar не совпала");
    }

    fs::rename(&staging_path, &jar_path).await.context(format!(
        "Не удалось заменить authlib-injector.jar новой версией {:?}",
        jar_path
    ))?;

    let version_meta = serde_json::json!({ "version": latest.version });
    write_atomic(&version_path, version_meta.to_string().as_bytes())
        .await
        .context("Не удалось записать версию authlib-injector")?;

    Ok(jar_path)
}

fn authlib_scratch_path() -> Result<PathBuf> {
    Ok(launcher_path(None)?
        .join("manifest")
        .join("authlib-latest.json"))
}

async fn authlib_cache_fresh(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path).await else {
        return false;
    };
    let Ok(modified) = metadata.modified() else {
        return false;
    };
    modified.elapsed().is_ok_and(|age| age < AUTHLIB_LATEST_TTL)
}

async fn fetch_authlib_latest(latest_url: &str, scratch_path: &Path) -> Result<AuthlibLatest> {
    let mut refetched = false;
    loop {
        if !authlib_cache_fresh(scratch_path).await {
            let _ = fs::remove_file(scratch_path).await;
            download_file(latest_url, scratch_path).await?;
        }
        let scratch = scratch_path.to_path_buf();
        let parsed: Result<AuthlibLatest> = blocking(
            "Не удалось разобрать манифест authlib-injector",
            move || -> Result<AuthlibLatest> {
                let bytes = std::fs::read(&scratch)?;
                Ok(serde_json::from_slice(&bytes)?)
            },
        )
        .await?;
        match parsed {
            Ok(latest) => return Ok(latest),
            Err(e) => {
                let _ = fs::remove_file(scratch_path).await;
                if refetched {
                    return Err(e.context("Не удалось разобрать манифест authlib-injector"));
                }
                refetched = true;
            }
        }
    }
}

async fn installed_authlib_version(version_path: PathBuf) -> Result<Option<String>> {
    blocking(
        "Не удалось прочитать версию authlib-injector",
        move || {
            std::fs::read(&version_path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                .and_then(|value| {
                    value
                        .get("version")
                        .and_then(|v| v.as_str())
                        .map(|v| v.to_string())
                })
        },
    )
    .await
}

#[cfg(test)]
mod tests;
