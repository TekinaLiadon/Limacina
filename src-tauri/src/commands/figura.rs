use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use tokio::fs;
use tokio::sync::Mutex;

use crate::state::config::validated_project_name;
use crate::utils::allowlisted_read::AllowlistedRead;
use crate::utils::download_file::write_atomic;
use crate::utils::env_info::{is_valid_folder_name, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::{is_not_found_error, list_dir_entries};
use crate::utils::ipc_headers::{optional_header, raw_body, required_text_header};
use crate::utils::tauri_err::CommandResult;
use crate::utils::zip::extract_zip_with_wrap;
use crate::{log_err, log_info};

const FIGURA_DIR: &str = "figura";
const AVATARS_DIR: &str = "avatars";
const AVATAR_META_FILE: &str = "avatar.json";
const AVATAR_MODEL_FILE: &str = "model.bbmodel";
const STAGING_DIR: &str = ".staging";
const TEXTURE_DATA_URL_MARKER: &[u8] = b"data:image/png";
const META_MAX_BYTES: u64 = 64 * 1024;
const MODEL_MAX_BYTES: u64 = 8 * 1024 * 1024;
const ARCHIVE_EXT: &str = "zip";
const ARCHIVE_MAX_BYTES: u64 = 64 * 1024 * 1024;
const EXTRACT_MAX_BYTES: u64 = 128 * 1024 * 1024;

const PROJECT_NAME_HEADER: &str = "Project-Name";
const AVATAR_NAME_HEADER: &str = "Avatar-Name";
const AVATAR_OVERWRITE_HEADER: &str = "Avatar-Overwrite";

const AVATAR_META_READ: AllowlistedRead =
    AllowlistedRead::new("json", META_MAX_BYTES, 1024, "КБ", "avatar.json аватара");
const AVATAR_MODEL_READ: AllowlistedRead = AllowlistedRead::new(
    "bbmodel",
    MODEL_MAX_BYTES,
    1024 * 1024,
    "МБ",
    "модели аватара",
);
const AVATAR_ARCHIVE_READ: AllowlistedRead = AllowlistedRead::new(
    ARCHIVE_EXT,
    ARCHIVE_MAX_BYTES,
    1024 * 1024,
    "МБ",
    "архива аватара",
);

static FIGURA_INSTALL_LOCK: Mutex<()> = Mutex::const_new(());
static TEMP_ARCHIVE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiguraAvatarEntry {
    pub name: String,
    pub authors: Vec<String>,
    pub description: String,
    pub has_model: bool,
    pub has_texture: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct FiguraAvatarMeta {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    authors: Vec<String>,
    #[serde(default)]
    color: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiguraAvatarData {
    pub name: String,
    pub authors: Vec<String>,
    pub description: String,
    pub color: Option<String>,
    pub model: Vec<u8>,
}

fn avatars_dir(project_name: &str) -> Result<PathBuf> {
    Ok(launcher_path(Some(project_name))?
        .join(FIGURA_DIR)
        .join(AVATARS_DIR))
}

fn validated_avatar_name(raw: &str) -> Result<&str> {
    let name = raw.trim();
    if !is_valid_folder_name(name) {
        bail!(LauncherError::InvalidInput(format!(
            "Некорректное имя аватара Figura: {raw}"
        )));
    }
    Ok(name)
}

async fn is_dir(path: &Path) -> bool {
    fs::metadata(path)
        .await
        .map(|metadata| metadata.is_dir())
        .unwrap_or(false)
}

async fn is_file(path: &Path) -> bool {
    fs::metadata(path)
        .await
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
}

async fn load_avatar_meta(dir: &Path) -> Result<FiguraAvatarMeta> {
    let path = dir.join(AVATAR_META_FILE);
    if !is_file(&path).await {
        return Ok(FiguraAvatarMeta::default());
    }
    let path_str = path.to_str().ok_or_else(|| {
        LauncherError::DiskIo(format!("Некорректный путь avatar.json: {:?}", path))
    })?;
    let bytes = AVATAR_META_READ.read(path_str).await?;
    serde_json::from_slice::<FiguraAvatarMeta>(&bytes)
        .with_context(|| format!("Не удалось разобрать avatar.json {:?}", path))
}

async fn read_avatar_meta(dir: &Path) -> FiguraAvatarMeta {
    match load_avatar_meta(dir).await {
        Ok(meta) => meta,
        Err(e) => {
            log_err!("Не удалось прочитать avatar.json: {e:#}");
            FiguraAvatarMeta::default()
        }
    }
}

async fn has_embedded_texture(model_path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(model_path).await else {
        return false;
    };
    if !metadata.is_file() || metadata.len() > MODEL_MAX_BYTES {
        return false;
    }
    let Ok(bytes) = fs::read(model_path).await else {
        return false;
    };
    bytes
        .windows(TEXTURE_DATA_URL_MARKER.len())
        .any(|window| window == TEXTURE_DATA_URL_MARKER)
}

async fn avatar_entry(dir: &Path, name: &str) -> FiguraAvatarEntry {
    let meta = read_avatar_meta(dir).await;
    let model_path = dir.join(AVATAR_MODEL_FILE);
    let has_model = is_file(&model_path).await;
    FiguraAvatarEntry {
        name: name.to_string(),
        authors: meta.authors,
        description: meta.description,
        has_model,
        has_texture: has_model && has_embedded_texture(&model_path).await,
    }
}

async fn list_avatars(project_name: &str) -> Result<Vec<FiguraAvatarEntry>> {
    let dir = avatars_dir(project_name)?;
    let entries = match list_dir_entries(&dir).await {
        Ok(entries) => entries,
        Err(e) if is_not_found_error(&e) => {
            log_info!("Каталог аватаров Figura отсутствует: {:?}", dir);
            return Ok(Vec::new());
        }
        Err(e) => {
            return LauncherError::classify(
                Err(e).with_context(|| format!("Не удалось прочитать каталог аватаров {dir:?}")),
                LauncherError::DiskIo,
            );
        }
    };

    let mut avatars = Vec::new();
    for entry in entries {
        let path = entry.path();
        if !is_dir(&path).await {
            continue;
        }
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if name.starts_with('.') || validated_avatar_name(name).is_err() {
            continue;
        }
        avatars.push(avatar_entry(&path, name).await);
    }
    avatars.sort_by(|a, b| a.name.cmp(&b.name));
    log_info!("Найдено аватаров Figura: {}", avatars.len());
    Ok(avatars)
}

async fn read_avatar(project_name: &str, avatar_name: &str) -> Result<FiguraAvatarData> {
    let name = validated_avatar_name(avatar_name)?;
    let dir = avatars_dir(project_name)?.join(name);
    if !is_dir(&dir).await {
        bail!(LauncherError::DiskIo(format!(
            "Аватар Figura «{name}» не найден"
        )));
    }

    let meta = load_avatar_meta(&dir).await?;
    let model_path = dir.join(AVATAR_MODEL_FILE);
    if !is_file(&model_path).await {
        bail!(LauncherError::DiskIo(format!(
            "В аватаре Figura «{name}» нет файла {AVATAR_MODEL_FILE}"
        )));
    }
    let model_path_str = model_path.to_str().ok_or_else(|| {
        LauncherError::DiskIo(format!(
            "Некорректный путь модели аватара Figura: {:?}",
            model_path
        ))
    })?;
    let model = AVATAR_MODEL_READ.read(model_path_str).await?;
    let display_name = if meta.name.trim().is_empty() {
        name.to_string()
    } else {
        meta.name.clone()
    };

    log_info!(
        "Аватар Figura прочитан: {name} ({} байт модели)",
        model.len()
    );
    Ok(FiguraAvatarData {
        name: display_name,
        authors: meta.authors,
        description: meta.description,
        color: meta.color,
        model,
    })
}

async fn remove_dir_best_effort(path: &Path) {
    if !path.exists() {
        return;
    }
    if let Err(e) = fs::remove_dir_all(path).await {
        log_err!("Не удалось удалить каталог {:?}: {e:#}", path);
    }
}

fn temp_archive_path(staging_dir: &Path, name: &str) -> PathBuf {
    let seq = TEMP_ARCHIVE_SEQ.fetch_add(1, Ordering::Relaxed);
    staging_dir.join(format!("{name}.{seq}.{ARCHIVE_EXT}"))
}

async fn avatar_root(extracted: &Path) -> Result<PathBuf> {
    if is_file(&extracted.join(AVATAR_MODEL_FILE)).await {
        return Ok(extracted.to_path_buf());
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    let entries = list_dir_entries(extracted)
        .await
        .with_context(|| format!("Не удалось прочитать распакованный архив {:?}", extracted))?;
    for entry in entries {
        let path = entry.path();
        if is_file(&path.join(AVATAR_MODEL_FILE)).await {
            candidates.push(path);
        }
    }
    match candidates.len() {
        0 => bail!(LauncherError::InvalidInput(format!(
            "В архиве аватара не найден файл {AVATAR_MODEL_FILE}"
        ))),
        1 => Ok(candidates.remove(0)),
        _ => bail!(LauncherError::InvalidInput(
            "Архив содержит несколько аватаров, нужен ровно один".to_string()
        )),
    }
}

async fn install_avatar_from_archive(
    project_name: &str,
    avatar_name: &str,
    archive_path: &Path,
    overwrite: bool,
) -> Result<()> {
    install_avatar_from_archive_limited(
        project_name,
        avatar_name,
        archive_path,
        overwrite,
        EXTRACT_MAX_BYTES,
    )
    .await
}

async fn install_avatar_from_archive_limited(
    project_name: &str,
    avatar_name: &str,
    archive_path: &Path,
    overwrite: bool,
    extract_limit: u64,
) -> Result<()> {
    let name = validated_avatar_name(avatar_name)?;
    let root = avatars_dir(project_name)?;
    let target = root.join(name);

    let _guard = FIGURA_INSTALL_LOCK.lock().await;
    if is_dir(&target).await && !overwrite {
        bail!(LauncherError::FiguraAvatarExists(name.to_string()));
    }
    let staging_dir = root.join(STAGING_DIR).join(format!(
        "{name}.{}",
        TEMP_ARCHIVE_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(e) = fs::create_dir_all(&staging_dir).await {
        return Err(LauncherError::DiskIo(format!(
            "Не удалось создать временный каталог {:?}: {e:#}",
            staging_dir
        ))
        .into());
    }

    let result = install_avatar_staged(&staging_dir, &target, archive_path, extract_limit).await;
    remove_dir_best_effort(&staging_dir).await;
    let _ = fs::remove_dir(root.join(STAGING_DIR)).await;
    result
}

async fn install_avatar_staged(
    staging_dir: &Path,
    target: &Path,
    archive_path: &Path,
    extract_limit: u64,
) -> Result<()> {
    let extract_dir = staging_dir.join("extracted");
    fs::create_dir_all(&extract_dir)
        .await
        .with_context(|| format!("Не удалось создать каталог распаковки {extract_dir:?}"))?;
    let archive = archive_path.to_path_buf();
    let extract_to = extract_dir.clone();
    crate::utils::blocking(
        "Не удалось распаковать архив аватара Figura",
        move || {
            extract_zip_with_wrap(&archive, &extract_to, extract_limit, |message| {
                LauncherError::InvalidInput(message)
            })
        },
    )
    .await??;

    let root = avatar_root(&extract_dir).await?;
    let backup = staging_dir.join("previous");
    if target.exists() {
        fs::rename(target, &backup)
            .await
            .with_context(|| format!("Не удалось отложить предыдущий аватар Figura {target:?}"))?;
    }
    if let Err(e) = fs::rename(&root, target).await {
        if backup.exists() {
            let _ = fs::rename(&backup, target).await;
        }
        return Err(e)
            .with_context(|| format!("Не удалось переместить аватар Figura в {target:?}"));
    }
    remove_dir_best_effort(&backup).await;
    log_info!("Аватар Figura установлен: {:?}", target);
    Ok(())
}

fn parse_install_request(
    headers: &tauri::http::HeaderMap,
    body: &tauri::ipc::InvokeBody,
) -> Result<(String, String, bool, Vec<u8>)> {
    let data = raw_body(
        body,
        "Архив аватара должен передаваться бинарным телом запроса",
    )?;
    let overwrite = optional_header(headers, AVATAR_OVERWRITE_HEADER, |raw| match raw {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    })?
    .unwrap_or(false);
    if data.len() as u64 > ARCHIVE_MAX_BYTES {
        return Err(LauncherError::InvalidInput(format!(
            "Архив аватара слишком большой: {} МБ, максимум {} МБ",
            data.len() / (1024 * 1024),
            ARCHIVE_MAX_BYTES / (1024 * 1024)
        ))
        .into());
    }
    Ok((
        required_text_header(headers, PROJECT_NAME_HEADER)?,
        required_text_header(headers, AVATAR_NAME_HEADER)?,
        overwrite,
        data,
    ))
}

#[tauri::command]
pub async fn read_figura_archive(path: String) -> CommandResult<tauri::ipc::Response> {
    let bytes = AVATAR_ARCHIVE_READ.read_selected(&path).await?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub async fn install_figura_avatar(request: tauri::ipc::Request<'_>) -> CommandResult<()> {
    let (project_name, avatar_name, overwrite, data) =
        parse_install_request(request.headers(), request.body())?;
    let project_name = validated_project_name(&project_name)?;
    let name = validated_avatar_name(&avatar_name)?;
    let root = avatars_dir(project_name)?;
    fs::create_dir_all(&root)
        .await
        .with_context(|| format!("Не удалось создать каталог аватаров {root:?}"))?;
    let staging_dir = root.join(STAGING_DIR);
    fs::create_dir_all(&staging_dir)
        .await
        .with_context(|| format!("Не удалось создать каталог установки {staging_dir:?}"))?;
    let archive_path = temp_archive_path(&staging_dir, name);
    write_atomic(&archive_path, &data).await?;
    let result = install_avatar_from_archive(project_name, name, &archive_path, overwrite).await;
    let _ = fs::remove_file(&archive_path).await;
    result?;
    Ok(())
}

#[tauri::command]
pub async fn list_figura_avatars(project_name: String) -> CommandResult<Vec<FiguraAvatarEntry>> {
    let project_name = validated_project_name(&project_name)?;
    Ok(list_avatars(project_name).await?)
}

#[tauri::command]
pub async fn read_figura_avatar(
    project_name: String,
    avatar_name: String,
) -> CommandResult<FiguraAvatarData> {
    let project_name = validated_project_name(&project_name)?;
    Ok(read_avatar(project_name, &avatar_name).await?)
}

#[cfg(test)]
mod tests;
