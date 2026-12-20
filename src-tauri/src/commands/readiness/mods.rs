use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::sync::Mutex;

use crate::launcher_server::downloader::require_api_client;
use crate::modrinth::structs::ModrinthManifest;
use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
use crate::utils::download_file::file_sha1;
use crate::utils::env_info::{is_safe_relative_path, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::http::{read_body_capped, read_error_body_text, send_launcher_server};

use super::ReadinessNode;

pub(super) const SYNC_ENDPOINT: &str = "/v1/launcher/files/sync";
pub(super) const OPTIONAL_MODS_ENDPOINT: &str = "/v1/launcher/files/optional-mods";
pub(super) const MODS_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const MAX_LIST_BODY_BYTES: u64 = 16 * 1024 * 1024;

pub(super) async fn check_mods(
    project: &ProjectConfig,
    state: &Mutex<GlobalState>,
) -> ReadinessNode {
    if project.online {
        return check_online_mods(project, state).await;
    }
    check_offline_mods(project).await
}

async fn check_online_mods(project: &ProjectConfig, state: &Mutex<GlobalState>) -> ReadinessNode {
    let ctx = match require_api_client(state).await {
        Ok(ctx) => ctx,
        Err(e) => return ReadinessNode::error(format!("Нет доступа к серверу: {e:#}")),
    };
    let sync_url = format!("{}{SYNC_ENDPOINT}", ctx.server_url);
    let optional_url = format!("{}{OPTIONAL_MODS_ENDPOINT}", ctx.server_url);
    let fetched = tokio::time::timeout(MODS_TIMEOUT, async {
        let sync_files = fetch_hash_list(&ctx.client, &sync_url).await?;
        let optional = fetch_hash_list(&ctx.client, &optional_url).await?;
        Ok::<_, anyhow::Error>((sync_files, optional))
    })
    .await;
    match fetched {
        Ok(Ok((sync_files, optional))) => verify_online_mods(project, sync_files, optional).await,
        Ok(Err(e)) => ReadinessNode::error(format!("Не удалось получить список модов: {e:#}")),
        Err(_) => ReadinessNode::error("Сервер не ответил за 5 секунд".to_string()),
    }
}

async fn fetch_hash_list(client: &reqwest::Client, url: &str) -> Result<HashMap<String, String>> {
    let response = send_launcher_server(client.get(url)).await.map_err(|e| {
        LauncherError::LauncherServer(format!("Не удалось отправить запрос на {url}: {e:#}"))
    })?;
    if !response.status().is_success() {
        let status = response.status();
        let body = read_error_body_text(response, url).await;
        return Err(LauncherError::HttpStatus {
            status: status.as_u16(),
            message: format!("Сервер вернул {status} при запросе списка модов: {body}"),
        }
        .into());
    }
    let bytes = read_body_capped(response, url, MAX_LIST_BODY_BYTES).await?;
    let list: HashMap<String, String> = serde_json::from_slice(&bytes)
        .with_context(|| format!("Не удалось разобрать список модов от {url}"))?;
    Ok(list)
}

async fn verify_online_mods(
    project: &ProjectConfig,
    sync_files: HashMap<String, String>,
    optional: HashMap<String, String>,
) -> ReadinessNode {
    let mods_dir = match launcher_path(Some(&project.project_name)) {
        Ok(base) => base.join("mods"),
        Err(e) => {
            return ReadinessNode::error(format!("Не удалось определить папку проекта: {e:#}"))
        }
    };
    let mut expected: Vec<(String, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (key, hash) in &sync_files {
        if let Some(node) = collect_expected_mod(&mut expected, &mut seen, key, hash, "mods/") {
            return node;
        }
    }
    for (key, hash) in &optional {
        if !project.optional_mods.contains(key) {
            continue;
        }
        if let Some(node) =
            collect_expected_mod(&mut expected, &mut seen, key, hash, "optional-mods/")
        {
            return node;
        }
    }
    expected.sort_by(|left, right| left.0.cmp(&right.0));
    check_mod_files(&mods_dir, expected).await
}

fn collect_expected_mod(
    expected: &mut Vec<(String, String)>,
    seen: &mut HashSet<String>,
    key: &str,
    hash: &str,
    prefix: &str,
) -> Option<ReadinessNode> {
    let name = key.strip_prefix(prefix)?;
    if name.is_empty() || !is_safe_relative_path(name) {
        return Some(ReadinessNode::error(format!(
            "Сервер передал недопустимый путь мода: {key}"
        )));
    }
    if seen.insert(name.to_string()) {
        expected.push((name.to_string(), hash.to_string()));
    }
    None
}

async fn check_mod_files(mods_dir: &Path, expected: Vec<(String, String)>) -> ReadinessNode {
    for (name, hash) in expected {
        let path = mods_dir.join(&name);
        if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
            return ReadinessNode::not_ready(format!("Мод не установлен: {name}"));
        }
        match file_sha1(&path).await {
            Ok(actual) if actual.eq_ignore_ascii_case(&hash) => {}
            Ok(_) => return ReadinessNode::not_ready(format!("Хеш мода не совпадает: {name}")),
            Err(e) => {
                return ReadinessNode::error(format!("Не удалось прочитать мод {name}: {e:#}"))
            }
        }
    }
    ReadinessNode::ready()
}

async fn check_offline_mods(project: &ProjectConfig) -> ReadinessNode {
    if project.mod_loader == ModLoader::Vanilla {
        return ReadinessNode::not_needed();
    }
    let base = match launcher_path(Some(&project.project_name)) {
        Ok(base) => base,
        Err(e) => {
            return ReadinessNode::error(format!("Не удалось определить папку проекта: {e:#}"))
        }
    };
    let manifest_path = base.join("modrinth.json");
    let content = match tokio::fs::read_to_string(&manifest_path).await {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ReadinessNode::ready(),
        Err(e) => return ReadinessNode::error(format!("Не удалось прочитать modrinth.json: {e}")),
    };
    let manifest: ModrinthManifest = match serde_json::from_str(&content) {
        Ok(manifest) => manifest,
        Err(e) => return ReadinessNode::error(format!("modrinth.json повреждён: {e}")),
    };
    let mods_dir = base.join("mods");
    let mut entries: Vec<&crate::modrinth::structs::ManifestEntry> =
        manifest.mods.values().collect();
    entries.sort_by(|left, right| left.filename.cmp(&right.filename));
    for entry in entries {
        if entry.filename.is_empty() || !is_safe_relative_path(&entry.filename) {
            return ReadinessNode::error(format!(
                "Недопустимое имя файла мода: {}",
                entry.filename
            ));
        }
        let path = mods_dir.join(&entry.filename);
        if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
            return ReadinessNode::not_ready(format!("Мод не установлен: {}", entry.filename));
        }
        match file_sha1(&path).await {
            Ok(actual) if actual.eq_ignore_ascii_case(&entry.sha1) => {}
            Ok(_) => {
                return ReadinessNode::not_ready(format!(
                    "Хеш мода не совпадает: {}",
                    entry.filename
                ))
            }
            Err(e) => {
                return ReadinessNode::error(format!(
                    "Не удалось прочитать мод {}: {e:#}",
                    entry.filename
                ))
            }
        }
    }
    ReadinessNode::ready()
}
