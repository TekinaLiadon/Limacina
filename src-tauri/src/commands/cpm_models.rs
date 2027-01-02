use std::sync::{Mutex as StdMutex, OnceLock};

use anyhow::{anyhow, Context, Result};
use tokio::sync::Mutex;

use crate::cpm::{
    build_link_definition, build_player_model_file, local_model_file_name, merge_selected_model,
    model_file_name, parse_cpm_config, rebind_selection, remove_selected_model, CpmModelEntry,
    CpmModelManifest, ModelFormat, RebindDecision, SKIN_TYPE_DEFAULT, SKIN_TYPE_SLIM,
};
use crate::launcher_server::user_content;
use crate::state::config::{current_project_config, validated_project_name};
use crate::state::dto::GlobalState;
use crate::utils::allowlisted_read::{has_extension, AllowlistedRead};
use crate::utils::backup_corrupt_file;
use crate::utils::download_file::{read_to_string_opt, write_atomic};
use crate::utils::env_info::launcher_path;
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::{ensure_parent_dir_with, write_json_atomic};
use crate::utils::ipc_headers::{
    optional_header, optional_text_header, raw_body, required_text_header,
};
use crate::utils::tauri_err::CommandResult;
use crate::{log_err, log_info};

const CPM_PROJECT_EXT: &str = "cpmproject";
const CPM_PROJECT_MAX_BYTES: u64 = 20 * 1024 * 1024;
const CPM_PROJECT_READ: AllowlistedRead = AllowlistedRead::new(
    CPM_PROJECT_EXT,
    CPM_PROJECT_MAX_BYTES,
    1024 * 1024,
    "МБ",
    "модели",
);

const PROJECT_NAME_HEADER: &str = "Project-Name";
const MODEL_NAME_HEADER: &str = "Model-Name";
const MODEL_URL_HEADER: &str = "Model-Url";
const MODEL_ID_HEADER: &str = "Model-Id";
const MODEL_SLIM_HEADER: &str = "Model-Slim";
const MODEL_FORMAT_HEADER: &str = "Model-Format";

static MODELS_MANIFEST_LOCK: Mutex<()> = Mutex::const_new(());

fn pending_cpm_project() -> &'static StdMutex<Option<String>> {
    static PENDING: OnceLock<StdMutex<Option<String>>> = OnceLock::new();
    PENDING.get_or_init(|| StdMutex::new(None))
}

fn is_cpm_project_path(path: &str) -> bool {
    has_extension(path, CPM_PROJECT_EXT)
}

pub fn extract_cpm_project_path(mut args: impl Iterator<Item = String>) -> Option<String> {
    args.find(|arg| is_cpm_project_path(arg))
}

pub fn store_cpm_project_path(path: Option<String>) {
    if let Some(path) = path.as_deref() {
        if let Err(e) = crate::utils::path_access::approve_selected_file(std::path::Path::new(path))
        {
            log_err!("Не удалось одобрить путь проекта CPM {path}: {e:#}");
        }
    }
    let mut pending = pending_cpm_project()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *pending = path;
}

#[tauri::command]
pub async fn take_cpm_project_path() -> CommandResult<Option<String>> {
    let mut pending = pending_cpm_project()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    Ok(pending.take())
}

#[tauri::command]
pub async fn read_cpm_project_file(path: String) -> CommandResult<tauri::ipc::Response> {
    let bytes = CPM_PROJECT_READ.read_selected(&path).await?;
    Ok(tauri::ipc::Response::new(bytes))
}

fn manifest_path(project_name: &str) -> Result<std::path::PathBuf> {
    Ok(launcher_path(Some("config"))?.join(format!("{project_name}.models.json")))
}

async fn read_manifest(project_name: &str) -> Result<CpmModelManifest> {
    let path = manifest_path(project_name)?;
    let Some(content) = read_to_string_opt(&path).await? else {
        return Ok(CpmModelManifest::default());
    };
    let mut manifest = match serde_json::from_str::<CpmModelManifest>(&content) {
        Ok(manifest) => manifest,
        Err(error) => {
            backup_corrupt_file(&path, "json.bak", &anyhow::Error::from(error))?;
            CpmModelManifest::default()
        }
    };
    for model in manifest.models.iter_mut() {
        model.format = Some(model.format.unwrap_or_default());
    }
    Ok(manifest)
}

#[cfg(test)]
pub(crate) async fn formats_by_server_id(
    project_name: &str,
) -> Result<std::collections::HashMap<i64, ModelFormat>> {
    let manifest = read_manifest(project_name).await?;
    let mut formats = std::collections::HashMap::new();
    for entry in manifest.models {
        if let Some(id) = entry.id {
            formats.insert(id, entry.format.unwrap_or_default());
        }
    }
    Ok(formats)
}

pub(crate) async fn model_state_by_server_id(
    project_name: &str,
) -> Result<std::collections::HashMap<i64, (ModelFormat, bool)>> {
    let manifest = read_manifest(project_name).await?;
    let selected = read_selected_model(project_name).await?;
    let mut states = std::collections::HashMap::new();
    for entry in manifest.models {
        if let Some(id) = entry.id {
            let active = selected.as_deref() == Some(entry.file.as_str());
            states.insert(id, (entry.format.unwrap_or_default(), active));
        }
    }
    Ok(states)
}

async fn save_manifest(project_name: &str, manifest: &CpmModelManifest) -> Result<()> {
    let path = manifest_path(project_name)?;
    write_json_atomic(&path, manifest, true, "манифест моделей").await
}

fn player_models_dir(project_name: &str) -> Result<std::path::PathBuf> {
    Ok(launcher_path(Some(project_name))?.join("player_models"))
}

fn cpm_config_path(project_name: &str) -> Result<std::path::PathBuf> {
    Ok(launcher_path(Some(project_name))?
        .join("config")
        .join("cpm.json"))
}

async fn read_selected_model(project_name: &str) -> Result<Option<String>> {
    let path = cpm_config_path(project_name)?;
    let Some(content) = read_to_string_opt(&path).await? else {
        return Ok(None);
    };
    Ok(parse_cpm_config(Some(&content))
        .get("selectedModel")
        .and_then(|v| v.as_str())
        .map(String::from))
}

async fn set_selected_model(project_name: &str, file_name: &str) -> Result<()> {
    let path = cpm_config_path(project_name)?;
    ensure_parent_dir_with(&path, "папку").await?;
    let existing = read_to_string_opt(&path).await?;
    if let Some(content) = merge_selected_model(existing.as_deref(), file_name)? {
        write_atomic(&path, content.as_bytes()).await?;
    }
    Ok(())
}

async fn clear_selected_model(project_name: &str) -> Result<()> {
    let path = cpm_config_path(project_name)?;
    let existing = read_to_string_opt(&path).await?;
    if let Some(content) = remove_selected_model(existing.as_deref())? {
        write_atomic(&path, content.as_bytes()).await?;
    }
    Ok(())
}

async fn remove_model_files(dir: &std::path::Path, files: &[String]) {
    for file in files {
        if let Err(e) = tokio::fs::remove_file(dir.join(file)).await {
            log_err!("Не удалось удалить файл модели {file:?}: {e:#}");
        }
    }
}

async fn write_player_model(
    dir: &std::path::Path,
    entry: &CpmModelEntry,
    data_block: &[u8],
) -> Result<()> {
    let container = build_player_model_file(&entry.name, data_block);
    let path = dir.join(&entry.file);
    write_atomic(&path, &container)
        .await
        .with_context(|| format!("Не удалось записать модель {path:?}"))
}

async fn write_link_stub(dir: &std::path::Path, entry: &CpmModelEntry, url: &str) -> Result<()> {
    let data_block = build_link_definition(url, entry.skin_type.unwrap_or(SKIN_TYPE_DEFAULT))?;
    write_player_model(dir, entry, &data_block).await
}

#[derive(Debug)]
struct PlayerModelRequest {
    project_name: String,
    name: String,
    url: Option<String>,
    model_id: Option<i64>,
    slim: Option<bool>,
    format: Option<ModelFormat>,
    data: Option<Vec<u8>>,
}

fn parse_player_model_request(
    headers: &tauri::http::HeaderMap,
    body: &tauri::ipc::InvokeBody,
) -> Result<PlayerModelRequest> {
    let bytes = raw_body(
        body,
        "Данные модели должны передаваться бинарным телом запроса",
    )?;
    let data = if bytes.is_empty() { None } else { Some(bytes) };
    let slim = optional_header(headers, MODEL_SLIM_HEADER, |raw| match raw {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    })?;
    let model_id = optional_header(headers, MODEL_ID_HEADER, |raw| raw.parse::<i64>().ok())?;
    let format = optional_header(headers, MODEL_FORMAT_HEADER, |raw| match raw {
        "cpm" => Some(ModelFormat::Cpm),
        "bbmodel" => Some(ModelFormat::Bbmodel),
        _ => None,
    })?;
    Ok(PlayerModelRequest {
        project_name: required_text_header(headers, PROJECT_NAME_HEADER)?,
        name: required_text_header(headers, MODEL_NAME_HEADER)?,
        url: optional_text_header(headers, MODEL_URL_HEADER)?,
        model_id,
        slim,
        format,
        data,
    })
}

#[tauri::command]
pub async fn save_player_model(request: tauri::ipc::Request<'_>) -> CommandResult<()> {
    let payload = parse_player_model_request(request.headers(), request.body())?;
    let project_name = validated_project_name(&payload.project_name)?;
    save_player_model_inner(
        project_name,
        payload.name,
        payload.url,
        payload.model_id,
        payload.slim,
        payload.data,
        payload.format,
    )
    .await?;
    Ok(())
}

async fn save_player_model_inner(
    project_name: &str,
    name: String,
    url: Option<String>,
    model_id: Option<i64>,
    slim: Option<bool>,
    data: Option<Vec<u8>>,
    format: Option<ModelFormat>,
) -> Result<()> {
    let format = Some(format.unwrap_or_default());
    let (model_data, entry) = match url {
        Some(url) => {
            let id = model_id.ok_or_else(|| {
                anyhow!(LauncherError::InvalidInput(
                    "Не указан идентификатор модели".to_string()
                ))
            })?;
            let skin_type = if slim.unwrap_or(false) {
                SKIN_TYPE_SLIM
            } else {
                SKIN_TYPE_DEFAULT
            };
            let entry = CpmModelEntry {
                id: Some(id),
                file: model_file_name(id, &name),
                name,
                url: Some(url),
                skin_type: Some(skin_type),
                offline: false,
                format,
            };
            (None, entry)
        }
        None => {
            let model_data = data.ok_or_else(|| {
                anyhow!(LauncherError::InvalidInput(
                    "Не переданы данные модели".to_string()
                ))
            })?;
            if model_data.len() as u64 > CPM_PROJECT_MAX_BYTES {
                return Err(anyhow!(LauncherError::InvalidInput(format!(
                    "Данные модели слишком большие: {} МБ, максимум {} МБ",
                    model_data.len() / (1024 * 1024),
                    CPM_PROJECT_MAX_BYTES / (1024 * 1024)
                ))));
            }
            let entry = CpmModelEntry {
                id: None,
                file: local_model_file_name(&name),
                name,
                url: None,
                skin_type: None,
                offline: true,
                format,
            };
            (Some(model_data), entry)
        }
    };

    let dir = player_models_dir(project_name)?;
    LauncherError::classify(
        tokio::fs::create_dir_all(&dir)
            .await
            .context("Не удалось создать папку моделей"),
        LauncherError::DiskIo,
    )?;

    let _guard = MODELS_MANIFEST_LOCK.lock().await;
    let mut manifest = read_manifest(project_name).await?;
    let mut displaced_files: Vec<String> = Vec::new();
    manifest.models.retain(|model| {
        let same = model.file == entry.file || (entry.id.is_some() && model.id == entry.id);
        if same && model.file != entry.file {
            displaced_files.push(model.file.clone());
        }
        !same
    });
    manifest.models.push(entry.clone());

    if let Some(model_data) = &model_data {
        write_player_model(&dir, &entry, model_data).await?;
    } else if let Some(link_url) = entry.url.as_deref() {
        write_link_stub(&dir, &entry, link_url).await?;
    } else {
        return Err(anyhow!(LauncherError::PlayerModel(
            "В манифесте моделей нет ссылки на модель".to_string()
        )));
    }
    save_manifest(project_name, &manifest).await?;
    set_selected_model(project_name, &entry.file).await?;

    remove_model_files(&dir, &displaced_files).await;

    log_info!("Модель сохранена в игру: {}", entry.file);
    Ok(())
}

pub async fn sync_player_models(state: &Mutex<GlobalState>) -> Result<()> {
    let config = current_project_config(state).await?;
    if !config.online {
        return Ok(());
    }
    let project_name = config.project_name;
    let uuid = state.lock().await.session_uuid()?;

    let items = user_content::list_models(state, uuid).await?;
    let server_ids: Vec<i64> = items.iter().filter_map(|i| i.id).collect();

    let _guard = MODELS_MANIFEST_LOCK.lock().await;
    let mut manifest = read_manifest(&project_name).await?;
    let dir = player_models_dir(&project_name)?;
    tokio::fs::create_dir_all(&dir).await?;
    let mut changed = false;

    let mut removed_files: Vec<String> = Vec::new();
    manifest.models.retain(|entry| {
        if entry.offline {
            return true;
        }
        let known = entry.id.map(|id| server_ids.contains(&id)).unwrap_or(false);
        if !known {
            removed_files.push(entry.file.clone());
        }
        known
    });
    if !removed_files.is_empty() {
        changed = true;
    }

    for entry in manifest.models.iter_mut() {
        if entry.offline {
            continue;
        }
        let mut url_changed = false;
        if let Some(item) = items.iter().find(|i| i.id == entry.id) {
            if entry.url.as_deref() != Some(item.url.as_str()) {
                entry.url = Some(item.url.clone());
                url_changed = true;
                changed = true;
            }
        }
        let url = entry.url.clone().ok_or_else(|| {
            anyhow!(LauncherError::PlayerModel(
                "В манифесте моделей нет ссылки на модель".to_string()
            ))
        })?;
        let exists = tokio::fs::try_exists(dir.join(&entry.file))
            .await
            .unwrap_or(false);
        if !exists || url_changed {
            write_link_stub(&dir, entry, &url).await?;
            changed = true;
        }
    }

    let mut added_new = false;
    for item in items.iter() {
        let Some(id) = item.id else { continue };
        if manifest.models.iter().any(|m| m.id == Some(id)) {
            continue;
        }
        let name = format!("Модель {}", id);
        let entry = CpmModelEntry {
            id: Some(id),
            file: model_file_name(id, &name),
            name,
            url: Some(item.url.clone()),
            skin_type: Some(SKIN_TYPE_DEFAULT),
            offline: false,
            format: Some(ModelFormat::Cpm),
        };
        write_link_stub(&dir, &entry, &item.url).await?;
        manifest.models.push(entry);
        added_new = true;
        changed = true;
    }

    let selected = read_selected_model(&project_name).await?;
    if changed {
        save_manifest(&project_name, &manifest).await?;
    }

    let selected_exists = match &selected {
        Some(file) => {
            !removed_files.contains(file)
                && tokio::fs::try_exists(dir.join(file)).await.unwrap_or(false)
        }
        None => false,
    };
    match rebind_selection(&manifest, selected.as_deref(), selected_exists, added_new) {
        RebindDecision::Keep => {}
        RebindDecision::Select(file) => {
            set_selected_model(&project_name, &file).await?;
            log_info!("Выбрана модель CPM: {file}");
        }
        RebindDecision::Clear => {
            clear_selected_model(&project_name).await?;
            log_info!("Выбор модели CPM сброшен: модель удалена с сервера");
        }
    }

    remove_model_files(&dir, &removed_files).await;

    log_info!("Синхронизация моделей CPM завершена");
    Ok(())
}

#[cfg(test)]
mod tests;
