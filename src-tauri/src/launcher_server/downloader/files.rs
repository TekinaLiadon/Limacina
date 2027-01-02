use crate::launcher_server::with_launcher_session;
use crate::log_err;
use crate::log_info;
use crate::state::dto::GlobalState;
use crate::utils::download_file::{file_sha1, write_stream_to_atomic};
use crate::utils::env_info::{is_safe_relative_path, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::http::{read_error_body_text, send_launcher_server_labeled};
use crate::utils::semaphore::{semaphore_core, SemaphoreInfo, MAX_CONCURRENT_DOWNLOADS};
use crate::utils::step_events::StepHandle;
use anyhow::{Context, Result};
use futures::future::BoxFuture;
use reqwest::Client;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use tokio::sync::Mutex;

use super::auth::{online_api_context, ApiContext};
use super::list::fetch_online_list;

#[derive(Serialize)]
struct BodyFile {
    url: String,
}

pub(super) async fn download_file(
    client: &Client,
    file_path: &Path,
    url: &str,
    server_url: &str,
) -> Result<()> {
    log_info!("[download] Запрос файла: {} -> {:?}", url, file_path);
    let body = BodyFile {
        url: url.to_string(),
    };

    let response = send_launcher_server_labeled(
        client
            .post(format!("{}/v1/launcher/files/download", server_url))
            .json(&body),
        || format!("Не удалось отправить запрос на сервер для файла {url}"),
    )
    .await?;

    if !response.status().is_success() {
        let status = response.status();
        let body = read_error_body_text(response, url).await;
        log_err!(
            "[download] Ошибка сервера {} при скачивании {}: {}",
            status,
            url,
            body
        );
        return Err(LauncherError::HttpStatus {
            status: status.as_u16(),
            message: format!(
                "Сервер вернул {status} при скачивании {url}: {body} (путь: {file_path:?})"
            ),
        }
        .into());
    }

    let total_bytes = write_stream_to_atomic(response, file_path, url).await?;
    log_info!("[download] Скачано {} байт: {}", total_bytes, url);
    Ok(())
}

pub(crate) fn file_downloader(
    client: Client,
    server_url: String,
) -> impl Fn(String, PathBuf) -> BoxFuture<'static, Result<()>> + Send + Sync + 'static {
    move |url: String, dest: PathBuf| {
        let client = client.clone();
        let server_url = server_url.clone();
        Box::pin(async move { download_file(&client, &dest, &url, &server_url).await })
    }
}

pub(super) async fn download_and_verify(
    client: &Client,
    file_path: &Path,
    url: &str,
    server_url: &str,
    expected_hash: Option<&str>,
) -> Result<()> {
    let downloader = file_downloader(client.clone(), server_url.to_string());
    let url = url.to_string();
    crate::utils::download_file::download_and_verify_with(
        file_path,
        expected_hash,
        false,
        move |dest| downloader(url.clone(), dest),
    )
    .await?;
    Ok(())
}

pub(crate) const OPTIONAL_MODS_ENDPOINT: &str = "/v1/launcher/files/optional-mods";
pub(crate) const SYNC_ENDPOINT: &str = "/v1/launcher/files/sync";

pub(super) struct SyncSource {
    pub(super) endpoint: &'static str,
    pub(super) list_step_id: &'static str,
    pub(super) list_step_label: &'static str,
    pub(super) download_step_id: &'static str,
    pub(super) download_step_label: &'static str,
    pub(super) log_prefix: &'static str,
    pub(super) item: &'static str,
    pub(super) noun: &'static str,
    pub(super) offline_note: &'static str,
}

pub(super) const FILES_SOURCE: SyncSource = SyncSource {
    endpoint: "/v1/launcher/files/list",
    list_step_id: "files.list",
    list_step_label: "Получение списка обязательных файлов",
    download_step_id: "files.download",
    download_step_label: "Синхронизация обязательных файлов",
    log_prefix: "[files]",
    item: "файла",
    noun: "файлов",
    offline_note: "синхронизация с сервером не нужна",
};

pub(super) const OPTIONAL_MODS_SOURCE: SyncSource = SyncSource {
    endpoint: OPTIONAL_MODS_ENDPOINT,
    list_step_id: "mods.optional.list",
    list_step_label: "Получение списка необязательных модов",
    download_step_id: "mods.optional.download",
    download_step_label: "Синхронизация необязательных модов",
    log_prefix: "[optional-mods]",
    item: "мода",
    noun: "модов",
    offline_note: "",
};

pub(super) const ADDITIVE_SOURCE: SyncSource = SyncSource {
    endpoint: "/v1/launcher/files/additive",
    list_step_id: "additive.list",
    list_step_label: "Получение списка добавочных папок",
    download_step_id: "additive.download",
    download_step_label: "Синхронизация добавочных папок",
    log_prefix: "[additive]",
    item: "файла",
    noun: "файлов",
    offline_note: "синхронизация с сервером не нужна",
};

pub(super) const SYNC_SOURCE: SyncSource = SyncSource {
    endpoint: SYNC_ENDPOINT,
    list_step_id: "sync.list",
    list_step_label: "Получение списка обязательных папок",
    download_step_id: "sync.download",
    download_step_label: "Синхронизация обязательных папок",
    log_prefix: "[sync]",
    item: "файла",
    noun: "файлов",
    offline_note: "синхронизация с сервером не нужна",
};

#[derive(Serialize, Default)]
pub struct FilesSyncReport {
    pub total: usize,
    pub downloaded: usize,
    pub skipped: bool,
}

pub(super) struct FolderSync {
    pub(super) ctx: ApiContext,
    pub(super) list: Option<HashMap<String, String>>,
    pub(super) report: FilesSyncReport,
}

pub(super) async fn sync_folder_set<F>(
    project_name: &str,
    state: &Mutex<GlobalState>,
    source: &SyncSource,
    folders: &[String],
    empty_log: &str,
    context: &str,
    fetch: F,
) -> Result<Option<FolderSync>>
where
    F: for<'a> Fn(
            &'a Client,
            &'a str,
            &'a str,
        ) -> BoxFuture<'a, Result<Option<HashMap<String, String>>>>
        + Send
        + Sync,
{
    with_launcher_session(state, || async {
        let Some(ctx) = online_api_context(project_name, state, source).await? else {
            return Ok(None);
        };
        let core = launcher_path(Some(project_name))?;
        let file_list = if folders.is_empty() {
            log_info!("{}", empty_log);
            let list_step = StepHandle::start(source.list_step_id, source.list_step_label);
            list_step.finish(true);
            None
        } else {
            fetch(&ctx.client, &ctx.server_url, project_name).await?
        };
        let files = file_list.clone().unwrap_or_default();
        let download_step = StepHandle::start(source.download_step_id, source.download_step_label);
        let report = sync_server_files(&ctx, &files, &core, download_step, source, |key: &str| {
            PathBuf::from(key)
        })
        .await
        .with_context(|| context.to_string())?;
        Ok(Some(FolderSync {
            ctx,
            list: file_list,
            report,
        }))
    })
    .await
}

pub(super) async fn sync_server_files(
    ctx: &ApiContext,
    list: &HashMap<String, String>,
    base_dir: &Path,
    step: StepHandle,
    source: &SyncSource,
    dest_for: impl Fn(&str) -> PathBuf,
) -> Result<FilesSyncReport> {
    let client = ctx.client.clone();
    let server_url = ctx.server_url.clone();
    let prefix = source.log_prefix;

    let mut files_to_download: Vec<String> = Vec::new();

    for (key, expected_hash) in list {
        let relative = dest_for(key);
        if !is_safe_relative_path(key)
            || !relative
                .components()
                .any(|component| matches!(component, Component::Normal(_)))
        {
            log_err!("{} Отклонён небезопасный путь от сервера: {}", prefix, key);
            step.fail(format!("Сервер передал недопустимый путь: {}", key));
            return Err(LauncherError::InvalidModFilename(format!(
                "Сервер передал недопустимый путь {}: {}",
                source.item, key
            ))
            .into());
        }

        let file_path = base_dir.join(relative);
        if !file_path.exists() {
            log_info!("{} Отсутствует: {}", prefix, dest_for(key).display());
            files_to_download.push(key.clone());
        } else {
            match file_sha1(&file_path).await {
                Ok(hash) if hash == *expected_hash => continue,
                Ok(hash) => {
                    log_info!(
                        "{} Изменился: {} (ожидается {}, есть {})",
                        prefix,
                        dest_for(key).display(),
                        expected_hash,
                        hash
                    );
                    files_to_download.push(key.clone());
                }
                Err(e) => {
                    log_info!(
                        "{} Ошибка чтения {}: {}",
                        prefix,
                        dest_for(key).display(),
                        e
                    );
                    files_to_download.push(key.clone());
                }
            }
        }
    }

    let total = files_to_download.len();
    log_info!("{} К скачиванию: {} из {}", prefix, total, list.len());
    step.set_total(total as u64);

    if total == 0 {
        log_info!("{} Всё актуально, скачивание не требуется", prefix);
        step.finish(true);
        return Ok(FilesSyncReport {
            total: list.len(),
            downloaded: 0,
            skipped: true,
        });
    }
    for key in &files_to_download {
        log_info!("{} Будет скачан: {}", prefix, key);
    }

    let semaphore_list: Vec<SemaphoreInfo> = files_to_download
        .iter()
        .map(|key| SemaphoreInfo {
            url: key.clone(),
            dest: dest_for(key),
        })
        .collect();

    log_info!(
        "{} Начало скачивания {} {} (макс. {} параллельно)",
        prefix,
        total,
        source.noun,
        MAX_CONCURRENT_DOWNLOADS
    );
    let step_counter = step.clone();
    let verify_hashes: HashMap<String, String> = files_to_download
        .iter()
        .filter_map(|key| list.get(key).cloned().map(|hash| (key.clone(), hash)))
        .collect();
    let download_futures = semaphore_core(
        base_dir.to_path_buf(),
        semaphore_list,
        move |url, dest| {
            let client = client.clone();
            let server_url = server_url.clone();
            let expected = verify_hashes.get(&url).cloned();
            async move {
                download_and_verify(&client, &dest, &url, &server_url, expected.as_deref()).await
            }
        },
        Some(move |_: &str| step_counter.inc()),
    );

    let results = futures::future::join_all(download_futures).await;

    let mut downloaded = 0;
    let mut errors = 0;
    for res in &results {
        match res {
            Ok(()) => downloaded += 1,
            Err(e) => {
                errors += 1;
                log_err!("{} Ошибка: {:?}", prefix, e);
            }
        }
    }

    log_info!(
        "{} Итого: скачано {}, ошибок: {}, всего: {}",
        prefix,
        downloaded,
        errors,
        total
    );

    if crate::state::launch_state::is_launch_cancelled() {
        step.fail("Загрузка отменена");
        return Err(LauncherError::Cancelled.into());
    }

    if errors > 0 {
        step.fail(format!("Не удалось скачать {}: {}", source.noun, errors));
    } else {
        step.finish(false);
    }

    for res in results {
        res?;
    }

    Ok(FilesSyncReport {
        total: list.len(),
        downloaded,
        skipped: false,
    })
}

pub async fn download_all_files(
    project_name: String,
    state: &Mutex<GlobalState>,
) -> Result<FilesSyncReport> {
    with_launcher_session(state, || async {
        let Some((ctx, file_list)) = fetch_online_list(&project_name, state, &FILES_SOURCE).await?
        else {
            return Ok(FilesSyncReport::default());
        };

        let core = launcher_path(Some(&project_name))?;

        log_info!("[files] Получено файлов от сервера: {}", file_list.len());
        log_info!("[files] Папка проекта: {:?}", core);

        let download_step = StepHandle::start(
            FILES_SOURCE.download_step_id,
            FILES_SOURCE.download_step_label,
        );
        sync_server_files(
            &ctx,
            &file_list,
            &core,
            download_step,
            &FILES_SOURCE,
            |key: &str| PathBuf::from(key),
        )
        .await
    })
    .await
}

#[cfg(test)]
mod tests;
