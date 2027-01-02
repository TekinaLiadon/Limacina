use crate::utils::errors::LauncherError;
use anyhow::{bail, Context, Result};
use md5::{Digest, Md5};
use serde::Serialize;
use tauri::State;
use tokio::sync::Mutex;

use crate::launcher_server::user_content::{self, UserContentItem};
use crate::offline::{delete_offline_skin_files, offline_skin_paths, parse_offline_skin_model};
use crate::state::config::{current_project_config, validated_project_name};
use crate::state::dto::GlobalState;
use crate::utils::allowlisted_read::AllowlistedRead;
use crate::utils::download_file::{download_file_limited, write_atomic};
use crate::utils::env_info::{ensure_safe_relative_path, launcher_path};
use crate::utils::fs_ops::ensure_parent_dir_sync;
use crate::utils::hex::digest_hex;
use crate::utils::ipc_headers::{raw_body, required_text_header};
use crate::utils::tauri_err::CommandResult;
use crate::{log_err, log_info};

#[derive(Serialize)]
pub struct SessionInfo {
    pub uuid: String,
    pub username: String,
}

#[tauri::command]
pub async fn get_session_info(
    state: State<'_, Mutex<GlobalState>>,
) -> CommandResult<Option<SessionInfo>> {
    let state = state.lock().await;
    Ok(state.session.as_ref().map(|s| SessionInfo {
        uuid: s.uuid.clone(),
        username: s.username.clone(),
    }))
}

#[tauri::command]
pub async fn clear_session(state: State<'_, Mutex<GlobalState>>) -> CommandResult<()> {
    let mut state = state.lock().await;
    state.session = None;
    Ok(())
}

const SKIN_MODEL_HEADER: &str = "Skin-Model";
const PROJECT_NAME_HEADER: &str = "Project-Name";

#[tauri::command]
pub async fn upload_skin(
    state: State<'_, Mutex<GlobalState>>,
    request: tauri::ipc::Request<'_>,
) -> CommandResult<UserContentItem> {
    let (model, file_data) = parse_skin_request(&request, "загрузки скина")?;
    SKIN_FILE_READ.ensure_size(file_data.len() as u64)?;

    let item = user_content::upload_skin(&state, file_data, model.as_deref()).await?;
    Ok(item)
}

fn parse_skin_request(
    request: &tauri::ipc::Request<'_>,
    body_context: &str,
) -> Result<(Option<String>, Vec<u8>)> {
    let model = request
        .headers()
        .get(SKIN_MODEL_HEADER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| match value {
            "slim" => Some("slim".to_string()),
            "classic" => Some("classic".to_string()),
            _ => None,
        });

    let file_data = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.clone(),
        tauri::ipc::InvokeBody::Json(value) => LauncherError::classify(
            serde_json::from_value(value.clone())
                .with_context(|| format!("Некорректное тело запроса {body_context}")),
            LauncherError::InvalidInput,
        )?,
    };

    Ok((model, file_data))
}

#[tauri::command]
pub async fn list_skins(
    state: State<'_, Mutex<GlobalState>>,
    uuid: String,
) -> CommandResult<Vec<UserContentItem>> {
    let items = user_content::list_skins(&state, uuid).await?;
    Ok(items)
}

#[tauri::command]
pub async fn delete_skin(state: State<'_, Mutex<GlobalState>>, id: i64) -> CommandResult<()> {
    user_content::delete_skin(&state, id).await?;
    Ok(())
}

#[tauri::command]
pub async fn set_active_skin(state: State<'_, Mutex<GlobalState>>, id: i64) -> CommandResult<()> {
    user_content::set_active_skin(&state, id).await?;
    Ok(())
}

fn skin_cache_name(uuid: &str, url: &str) -> Result<String> {
    let hash = Md5::digest(url.as_bytes());
    let name = format!("{}_{}.png", uuid, digest_hex(hash));
    ensure_safe_relative_path(&name, "uuid профиля")?;
    Ok(name)
}

fn ensure_skin_origin(url: &str, server_url: Option<&str>) -> Result<()> {
    let Some(server_url) = server_url else {
        return Err(LauncherError::InvalidInput(
            "Скин можно получить только с сервера профиля".to_string(),
        )
        .into());
    };
    let skin = url::Url::parse(url)
        .map_err(|_| LauncherError::InvalidInput("Некорректная ссылка на скин".to_string()))?;
    if !matches!(skin.scheme(), "http" | "https") {
        return Err(LauncherError::InvalidInput(
            "Скин можно получить только по http(s)-ссылке".to_string(),
        )
        .into());
    }
    let origin = url::Url::parse(server_url).map_err(|_| {
        LauncherError::LauncherServer("Не удалось разобрать адрес сервера профиля".to_string())
    })?;
    if skin.scheme() != origin.scheme()
        || skin.host() != origin.host()
        || skin.port_or_known_default() != origin.port_or_known_default()
    {
        return Err(LauncherError::InvalidInput(
            "Скин можно получить только с сервера профиля".to_string(),
        )
        .into());
    }
    Ok(())
}

async fn get_profile_skin_inner(state: &Mutex<GlobalState>, url: &str) -> Result<Vec<u8>> {
    let config = current_project_config(state).await?;
    let server_url = config.resolved_server_url();
    let project_name = config.project_name;
    let uuid = state.lock().await.session_uuid()?;

    ensure_skin_origin(url, server_url.as_deref())?;

    let cache_dir = launcher_path(Some(&project_name))?.join("profile_skins");
    let file_name = skin_cache_name(&uuid, url)?;
    let cache_path = cache_dir.join(&file_name);
    let prefix = format!("{}_", uuid);

    crate::utils::blocking("Не удалось очистить кэш скинов", {
        let cache_dir = cache_dir.clone();
        let file_name = file_name.clone();
        let prefix = prefix.clone();
        move || {
            if let Ok(entries) = std::fs::read_dir(&cache_dir) {
                for entry in entries.flatten() {
                    if let Some(name) = entry.file_name().to_str() {
                        if name.starts_with(&prefix) && name != file_name {
                            let _ = std::fs::remove_file(entry.path());
                        }
                    }
                }
            }
        }
    })
    .await?;

    if !cache_path.exists() {
        download_file_limited(url, &cache_path, Some(SKIN_MAX_BYTES)).await?;
    }

    let cache_path_clone = cache_path.clone();
    let bytes = crate::utils::blocking(
        "Не удалось прочитать кэш скина",
        move || {
            std::fs::read(&cache_path_clone)
                .with_context(|| format!("Не удалось прочитать {:?}", cache_path_clone))
        },
    )
    .await??;
    Ok(bytes)
}

#[tauri::command]
pub async fn get_profile_skin(
    state: State<'_, Mutex<GlobalState>>,
    url: String,
) -> CommandResult<tauri::ipc::Response> {
    let bytes = get_profile_skin_inner(state.inner(), &url).await?;
    log_info!("Скин профиля получен из кэша: {}", url);
    Ok(tauri::ipc::Response::new(bytes))
}

const SKIN_EXT: &str = "png";
const SKIN_MAX_BYTES: u64 = 512 * 1024;
const SKIN_FILE_READ: AllowlistedRead =
    AllowlistedRead::new(SKIN_EXT, SKIN_MAX_BYTES, 1024, "КБ", "скина");

#[tauri::command]
pub async fn read_skin_file(path: String) -> CommandResult<tauri::ipc::Response> {
    let bytes = SKIN_FILE_READ.read_selected(&path).await?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub async fn upload_model(
    state: State<'_, Mutex<GlobalState>>,
    file_content: String,
) -> CommandResult<UserContentItem> {
    let item = user_content::upload_model(&state, file_content).await?;
    Ok(item)
}

#[tauri::command]
pub async fn list_models(
    state: State<'_, Mutex<GlobalState>>,
    uuid: String,
) -> CommandResult<Vec<UserContentItem>> {
    let project_name = current_project_config(&state).await?.project_name;
    let states = crate::commands::cpm_models::model_state_by_server_id(&project_name)
        .await
        .unwrap_or_default();
    let mut items = user_content::list_models(&state, uuid).await?;
    for item in items.iter_mut() {
        if let Some(id) = item.id {
            if let Some((format, active)) = states.get(&id) {
                item.format = Some(*format);
                item.active = *active;
            }
        }
    }
    Ok(items)
}

#[tauri::command]
pub async fn delete_model(state: State<'_, Mutex<GlobalState>>, id: i64) -> CommandResult<()> {
    user_content::delete_model(&state, id).await?;
    Ok(())
}

#[tauri::command]
pub async fn save_offline_skin(request: tauri::ipc::Request<'_>) -> CommandResult<()> {
    let (project_name, model, file_data) =
        parse_save_offline_skin_request(request.headers(), request.body())?;
    save_offline_skin_inner(&project_name, &model, file_data).await?;
    Ok(())
}

fn parse_save_offline_skin_request(
    headers: &tauri::http::HeaderMap,
    body: &tauri::ipc::InvokeBody,
) -> Result<(String, String, Vec<u8>)> {
    let project_name = required_text_header(headers, PROJECT_NAME_HEADER)?;
    let model = required_text_header(headers, SKIN_MODEL_HEADER)?;
    let file_data = raw_body(body, "Скин должен передаваться бинарным телом запроса")?;
    Ok((project_name, model, file_data))
}

async fn save_offline_skin_inner(
    project_name: &str,
    model: &str,
    file_data: Vec<u8>,
) -> Result<()> {
    let project_name = validated_project_name(project_name)?;
    if model != "slim" && model != "classic" {
        bail!(LauncherError::InvalidInput(
            "Некорректная модель скина".to_string()
        ));
    }
    SKIN_FILE_READ.ensure_size(file_data.len() as u64)?;

    let (png_path, meta_path) = offline_skin_paths(project_name)?;
    let png_path_for_dir = png_path.clone();

    crate::utils::blocking(
        "Не удалось подготовить каталог скинов",
        move || ensure_parent_dir_sync(&png_path_for_dir),
    )
    .await??;

    LauncherError::classify(
        write_atomic(&png_path, &file_data)
            .await
            .context("Не удалось записать локальный скин"),
        LauncherError::DiskIo,
    )?;

    let meta = serde_json::json!({ "model": model });
    if let Err(e) = write_atomic(&meta_path, meta.to_string().as_bytes()).await {
        let _ = tokio::fs::remove_file(&png_path).await;
        LauncherError::classify(
            Err(e).context("Не удалось записать метаданные локального скина"),
            LauncherError::DiskIo,
        )?;
    }

    log_info!("Локальный скин сохранён: {}", png_path.display());
    Ok(())
}

#[tauri::command]
pub async fn get_offline_skin(project_name: String) -> CommandResult<tauri::ipc::Response> {
    let project_name = validated_project_name(&project_name)?;
    let (png_path, _) = offline_skin_paths(project_name)?;
    let bytes = crate::utils::blocking(
        "Не удалось прочитать локальный скин",
        move || match std::fs::read(&png_path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => {
                log_err!("Не удалось прочитать локальный скин {:?}: {}", png_path, e);
                Vec::new()
            }
        },
    )
    .await?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub async fn get_offline_skin_model(project_name: String) -> CommandResult<Option<String>> {
    let project_name = validated_project_name(&project_name)?;
    let (_, meta_path) = offline_skin_paths(project_name)?;
    let model = crate::utils::blocking(
        "Не удалось прочитать модель локального скина",
        move || {
            std::fs::read(&meta_path)
                .ok()
                .and_then(|bytes| parse_offline_skin_model(&bytes))
        },
    )
    .await?;
    Ok(model)
}

#[tauri::command]
pub async fn delete_offline_skin(project_name: String) -> CommandResult<()> {
    let project_name = validated_project_name(&project_name)?;
    delete_offline_skin_files(project_name).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
