use crate::launcher_server::with_session_retry;
use crate::log_err;
use crate::log_info;
use crate::state::dto::GlobalState;
use crate::utils::download_file::{file_sha1, write_stream_to_atomic};
use crate::utils::env_info::{is_safe_relative_path, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::http::read_error_body_text;
use crate::utils::semaphore::{semaphore_core, SemaphoreInfo, MAX_CONCURRENT_DOWNLOADS};
use crate::utils::step_events::StepHandle;
use anyhow::Result;
use reqwest::Client;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use tokio::sync::Mutex;

use super::auth::ApiContext;
use super::list::fetch_online_list;

#[cfg(test)]
use super::build_auth_client;
#[cfg(test)]
use crate::state::dto::{ProjectConfig, SessionTokens};
#[cfg(test)]
use crate::test_support::step_event_id;
#[cfg(test)]
use crate::utils::step_events::StepEvent;
#[cfg(test)]
use mockito::Server;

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

    let response = crate::utils::http::send_launcher_server(
        client
            .post(format!("{}/v1/launcher/files/download", server_url))
            .json(&body),
    )
    .await
    .map_err(|e| {
        if LauncherError::is_cancelled_error(&e) {
            return e;
        }
        LauncherError::LauncherServer(format!(
            "Не удалось отправить запрос на сервер для файла {url}: {e:#}"
        ))
        .into()
    })?;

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

pub(super) async fn download_and_verify(
    client: &Client,
    file_path: &Path,
    url: &str,
    server_url: &str,
    expected_hash: Option<&str>,
) -> Result<()> {
    let client = client.clone();
    let url = url.to_string();
    let server_url = server_url.to_string();
    crate::utils::download_file::download_and_verify_with(
        file_path,
        expected_hash,
        false,
        move |dest| async move { download_file(&client, &dest, &url, &server_url).await },
    )
    .await?;
    Ok(())
}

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
    endpoint: "/v1/launcher/files/optional-mods",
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
    endpoint: "/v1/launcher/files/sync",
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
    let result = with_session_retry(state, || async {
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
    .await;

    LauncherError::classify(result, LauncherError::LauncherServer)
}

#[cfg(test)]
pub(super) async fn api_context(server: &Server) -> ApiContext {
    ApiContext {
        client: build_auth_client("test-token").expect("клиент"),
        server_url: server.url(),
    }
}

#[cfg(test)]
pub(super) fn state_with_server(server_url: &str, access_token: &str) -> Mutex<GlobalState> {
    Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: "Cordelia".to_string(),
            server_url: Some(server_url.to_string()),
            ..ProjectConfig::default()
        },
        session: Some(SessionTokens {
            access_token: access_token.to_string(),
            uuid: String::new(),
            username: "tester".to_string(),
            project_name: "Cordelia".to_string(),
        }),
        ..GlobalState::default()
    })
}

#[cfg(test)]
pub(super) fn state_with_folders(
    server_url: &str,
    sync_folders: &[&str],
    additive_folders: &[&str],
) -> Mutex<GlobalState> {
    Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: "Cordelia".to_string(),
            server_url: Some(server_url.to_string()),
            sync_folders: sync_folders
                .iter()
                .map(|folder| folder.to_string())
                .collect(),
            additive_folders: additive_folders
                .iter()
                .map(|folder| folder.to_string())
                .collect(),
            ..ProjectConfig::default()
        },
        session: Some(SessionTokens {
            access_token: "test-token".to_string(),
            uuid: String::new(),
            username: "tester".to_string(),
            project_name: "Cordelia".to_string(),
        }),
        ..GlobalState::default()
    })
}

#[cfg(test)]
pub(super) fn launch_terminals(id: &str) -> Vec<StepEvent> {
    use crate::utils::step_events::StepChannel;

    crate::utils::step_events::test_capture::captured()
        .into_iter()
        .filter(|(channel, event)| {
            matches!(channel, StepChannel::Launch)
                && matches!(event, StepEvent::Finished { .. } | StepEvent::Failed { .. })
                && step_event_id(event) == id
        })
        .map(|(_, event)| event)
        .collect()
}

#[cfg(test)]
pub(super) fn assert_finished(id: &str) {
    let terminals = launch_terminals(id);
    assert_eq!(
        terminals.len(),
        1,
        "шаг {id} должен завершиться ровно один раз: {terminals:?}"
    );
    assert!(
        matches!(terminals.first(), Some(StepEvent::Finished { .. })),
        "шаг {id} должен завершиться успехом: {terminals:?}"
    );
}

#[cfg(test)]
pub(super) fn assert_failed(id: &str) {
    let terminals = launch_terminals(id);
    assert_eq!(
        terminals.len(),
        1,
        "шаг {id} должен завершиться ровно один раз: {terminals:?}"
    );
    assert!(
        matches!(terminals.first(), Some(StepEvent::Failed { .. })),
        "шаг {id} должен завершиться ошибкой: {terminals:?}"
    );
}

#[cfg(test)]
mod mock_server_tests {
    use super::super::list::mock_sync_page;
    use super::*;
    use crate::auth::storage;
    use crate::commands::auth::wipe_project_credentials;
    use crate::launcher_server::downloader::download_sync_files;
    use crate::state::dto::{GlobalState, ProjectConfig};
    use crate::test_support::{
        rotation_payload, seed_online_project, sha1_hex, LauncherDirGuard, MockEnv,
    };
    use crate::utils::http::http_client;
    use mockito::{Matcher, Server};
    use serde_json::json;

    #[tokio::test]
    async fn sync_downloads_missing_and_changed_files_and_skips_intact() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_sync").await;

        let alpha = b"alpha config".to_vec();
        let beta = b"beta jar".to_vec();
        let gamma = b"gamma".to_vec();

        let alpha_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_body(Matcher::PartialJsonString(
                json!({"url": "configs/settings.json"}).to_string(),
            ))
            .match_header("authorization", "Bearer test-token")
            .with_status(200)
            .with_body(alpha.clone())
            .create_async()
            .await;
        let beta_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_body(Matcher::PartialJsonString(
                json!({"url": "mods/a.jar"}).to_string(),
            ))
            .match_header("authorization", "Bearer test-token")
            .with_status(200)
            .with_body(beta.clone())
            .create_async()
            .await;

        let list = HashMap::from([
            ("configs/settings.json".to_string(), sha1_hex(&alpha)),
            ("mods/a.jar".to_string(), sha1_hex(&beta)),
            ("configs/ok.json".to_string(), sha1_hex(&gamma)),
        ]);

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("configs")).unwrap();
        std::fs::create_dir_all(base.join("mods")).unwrap();
        std::fs::write(base.join("configs/ok.json"), &gamma).unwrap();
        std::fs::write(base.join("mods/a.jar"), b"stale").unwrap();

        let ctx = api_context(&server).await;
        let step = StepHandle::start("files.download", "Скачивание файлов");
        let report = sync_server_files(&ctx, &list, &base, step, &FILES_SOURCE, |key: &str| {
            PathBuf::from(key)
        })
        .await
        .expect("синхронизация файлов");

        assert_eq!(report.total, 3);
        assert_eq!(report.downloaded, 2);
        assert!(!report.skipped);
        assert_eq!(
            std::fs::read(base.join("configs/settings.json")).unwrap(),
            alpha
        );
        assert_eq!(std::fs::read(base.join("mods/a.jar")).unwrap(), beta);
        assert_eq!(std::fs::read(base.join("configs/ok.json")).unwrap(), gamma);

        alpha_mock.assert_async().await;
        beta_mock.assert_async().await;
    }

    #[tokio::test]
    async fn sync_server_files_does_not_delete_extra_files() {
        let MockEnv { dir, server } = MockEnv::acquire("files_sync_keeps_extra").await;
        let intact = b"intact mod".to_vec();
        let list = HashMap::from([("mods/a.jar".to_string(), sha1_hex(&intact))]);

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("mods")).unwrap();
        std::fs::write(base.join("mods/a.jar"), &intact).unwrap();
        std::fs::write(base.join("mods/extra.jar"), b"user mod").unwrap();

        let ctx = api_context(&server).await;
        let step = StepHandle::start("sync.download", "Синхронизация обязательных папок");
        let report = sync_server_files(&ctx, &list, &base, step, &SYNC_SOURCE, |key: &str| {
            PathBuf::from(key)
        })
        .await
        .expect("синхронизация без удаления");

        assert_eq!(report.downloaded, 0);
        assert_eq!(
            std::fs::read(base.join("mods/extra.jar")).unwrap(),
            b"user mod",
            "шаг синхронизации не удаляет лишние файлы — это делает только sync.clean"
        );
    }

    #[tokio::test]
    async fn sync_reports_error_when_downloaded_hash_mismatches() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_sync_bad_hash").await;
        server
            .mock("POST", "/v1/launcher/files/download")
            .with_status(200)
            .with_body("corrupt bytes")
            .create_async()
            .await;

        let expected_hash = sha1_hex(b"good bytes");
        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("mods")).unwrap();
        std::fs::write(base.join("mods/a.jar"), b"stale").unwrap();

        let list = HashMap::from([("mods/a.jar".to_string(), expected_hash)]);
        let ctx = api_context(&server).await;
        let step = StepHandle::start("files.download", "Скачивание файлов");
        let result = sync_server_files(&ctx, &list, &base, step, &FILES_SOURCE, |key: &str| {
            PathBuf::from(key)
        })
        .await;

        assert!(
            result.is_err(),
            "несовпадающий хеш должен давать ошибку, а не успешный отчёт"
        );
        assert_eq!(
            std::fs::read(base.join("mods/a.jar")).unwrap(),
            b"stale",
            "битая загрузка не должна перезаписывать существующий файл: прежнее содержимое переживает сбой"
        );
    }

    #[tokio::test]
    async fn sync_rejects_unsafe_paths_from_server() {
        let dir = LauncherDirGuard::acquire("files_unsafe").await;
        let server = Server::new_async().await;

        let list = HashMap::from([("../evil.jar".to_string(), "hash".to_string())]);
        let ctx = api_context(&server).await;
        let step = StepHandle::start("files.download", "Скачивание файлов");
        let result = sync_server_files(
            &ctx,
            &list,
            &dir.project_dir("Cordelia"),
            step,
            &FILES_SOURCE,
            |key: &str| PathBuf::from(key),
        )
        .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn sync_rejects_empty_and_curdir_paths_from_server() {
        let dir = LauncherDirGuard::acquire("files_unsafe_empty").await;
        let server = Server::new_async().await;
        let ctx = api_context(&server).await;

        for key in ["", ".", "./"] {
            let list = HashMap::from([(key.to_string(), "hash".to_string())]);
            let step = StepHandle::start("files.download", "Скачивание файлов");
            let result = sync_server_files(
                &ctx,
                &list,
                &dir.project_dir("Cordelia"),
                step,
                &FILES_SOURCE,
                |key: &str| PathBuf::from(key),
            )
            .await;

            assert!(
                result.is_err(),
                "путь {key:?} не должен приниматься: он указывает на саму папку проекта"
            );
        }
    }

    #[tokio::test]
    async fn download_all_files_redownloads_changed_server_file() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_entry_changed").await;

        let fresh = b"fresh config v2".to_vec();
        let intact = b"intact bytes".to_vec();

        let list_mock = server
            .mock("GET", "/v1/launcher/files/list")
            .with_status(200)
            .with_body(
                json!({
                    "configs/settings.json": sha1_hex(&fresh),
                    "configs/intact.json": sha1_hex(&intact),
                })
                .to_string(),
            )
            .create_async()
            .await;
        let changed_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_body(Matcher::PartialJsonString(
                json!({"url": "configs/settings.json"}).to_string(),
            ))
            .with_status(200)
            .with_body(fresh.clone())
            .create_async()
            .await;
        let intact_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_body(Matcher::PartialJsonString(
                json!({"url": "configs/intact.json"}).to_string(),
            ))
            .expect(0)
            .with_status(200)
            .with_body(intact.clone())
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("configs")).unwrap();
        std::fs::write(base.join("configs/settings.json"), b"stale local").unwrap();
        std::fs::write(base.join("configs/intact.json"), &intact).unwrap();

        let state = state_with_server(&server.url(), "test-token");

        let report = download_all_files("Cordelia".to_string(), &state)
            .await
            .expect("синхронизация файлов сервера");

        assert_eq!(report.total, 2);
        assert_eq!(report.downloaded, 1);
        assert!(!report.skipped);
        assert_eq!(
            std::fs::read(base.join("configs/settings.json")).unwrap(),
            fresh
        );
        assert_eq!(
            std::fs::read(base.join("configs/intact.json")).unwrap(),
            intact
        );

        list_mock.assert_async().await;
        changed_mock.assert_async().await;
        intact_mock.assert_async().await;
    }

    #[tokio::test]
    async fn download_sync_files_retries_after_401_with_rotated_token() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_auth_retry").await;
        let _capture = test_capture::CaptureGuard::new();

        let fresh = b"fresh config".to_vec();

        let expired_list = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .match_header("authorization", "Bearer access-stale")
            .with_status(401)
            .with_body("expired")
            .create_async()
            .await;
        let refresh_mock = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-old"}).to_string(),
            ))
            .with_status(200)
            .with_body(rotation_payload("access-2", "tok-new"))
            .create_async()
            .await;
        let rotated_list = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .match_header("authorization", "Bearer access-2")
            .with_status(200)
            .with_body(json!({"configs/settings.json": sha1_hex(&fresh)}).to_string())
            .create_async()
            .await;
        let download_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_header("authorization", "Bearer access-2")
            .with_status(200)
            .with_body(fresh.clone())
            .create_async()
            .await;

        seed_online_project("Cordelia", &server.url()).await;
        std::fs::create_dir_all(dir.project_dir("Cordelia").join("configs")).unwrap();
        storage::save_fallback("Cordelia", "tester", "refresh_token", "tok-old")
            .expect("сохранение refresh-токена");

        let state = state_with_server(&server.url(), "access-stale");
        let report = download_sync_files("Cordelia".to_string(), &state)
            .await
            .expect("синхронизация после ротации токена");

        assert_eq!(report.downloaded, 1);
        assert_eq!(
            std::fs::read(dir.project_dir("Cordelia").join("configs/settings.json")).unwrap(),
            fresh
        );
        assert_eq!(
            state
                .lock()
                .await
                .session
                .as_ref()
                .expect("сессия")
                .access_token,
            "access-2",
            "токен сессии должен обновиться после ротации"
        );

        expired_list.assert_async().await;
        refresh_mock.assert_async().await;
        rotated_list.assert_async().await;
        download_mock.assert_async().await;
    }

    #[tokio::test]
    async fn download_sync_files_updates_changed_and_keeps_extra_user_files() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync").await;
        let _capture = test_capture::CaptureGuard::new();

        let fresh = b"fresh config".to_vec();
        let intact = b"intact config".to_vec();

        let list_mock = mock_sync_page(
            &mut server,
            0,
            json!({
                "configs/a.json": sha1_hex(&fresh),
                "configs/b.json": sha1_hex(&intact),
            }),
            None,
        )
        .await;

        let changed_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_body(Matcher::PartialJsonString(
                json!({"url": "configs/a.json"}).to_string(),
            ))
            .with_status(200)
            .with_body(fresh.clone())
            .create_async()
            .await;
        let intact_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_body(Matcher::PartialJsonString(
                json!({"url": "configs/b.json"}).to_string(),
            ))
            .expect(0)
            .with_status(200)
            .with_body(intact.clone())
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("configs")).unwrap();
        std::fs::write(base.join("configs/a.json"), b"stale").unwrap();
        std::fs::write(base.join("configs/b.json"), &intact).unwrap();
        std::fs::write(base.join("configs/user-notes.txt"), b"mine").unwrap();

        let state = state_with_server(&server.url(), "test-token");
        let report = download_sync_files("Cordelia".to_string(), &state)
            .await
            .expect("синхронизация обязательных файлов");

        assert_eq!(report.total, 2);
        assert_eq!(report.downloaded, 1);
        assert_eq!(
            std::fs::read(base.join("configs/a.json")).unwrap(),
            fresh,
            "изменившийся файл должен перекачаться"
        );
        assert_eq!(
            std::fs::read(base.join("configs/b.json")).unwrap(),
            intact,
            "совпадающий по хешу файл не перезаписывается"
        );
        assert_eq!(
            std::fs::read(base.join("configs/user-notes.txt")).unwrap(),
            b"mine",
            "файл пользователя вне списка сервера не трогается"
        );
        changed_mock.assert_async().await;
        intact_mock.assert_async().await;
        list_mock.assert_async().await;
        assert_finished("sync.list");
        assert_finished("sync.download");
    }

    #[tokio::test]
    async fn download_sync_files_missing_endpoint_keeps_user_files() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_404").await;
        let _capture = test_capture::CaptureGuard::new();
        let list_mock = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(404)
            .with_body("not found")
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("configs")).unwrap();
        std::fs::write(base.join("configs/user.json"), b"mine").unwrap();

        let state = state_with_server(&server.url(), "test-token");
        let report = download_sync_files("Cordelia".to_string(), &state)
            .await
            .expect("недоступный эндпоинт не должен ломать запуск");

        assert_eq!(report.total, 0);
        assert_eq!(
            std::fs::read(base.join("configs/user.json")).unwrap(),
            b"mine",
            "без ответа сервера пользовательские файлы не удаляются"
        );
        list_mock.assert_async().await;
        assert_finished("sync.list");
        assert_finished("sync.download");
    }

    #[tokio::test]
    async fn download_sync_files_empty_list_keeps_user_files() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_empty").await;
        let _capture = test_capture::CaptureGuard::new();
        let list_mock = mock_sync_page(&mut server, 0, json!({}), Some("0")).await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("configs")).unwrap();
        std::fs::write(base.join("configs/user.json"), b"mine").unwrap();

        let state = state_with_server(&server.url(), "test-token");
        let report = download_sync_files("Cordelia".to_string(), &state)
            .await
            .expect("пустой список синхронизации");

        assert_eq!(report.total, 0);
        assert_eq!(
            std::fs::read(base.join("configs/user.json")).unwrap(),
            b"mine",
            "пустой список не означает очистку папок"
        );
        list_mock.assert_async().await;
        assert_finished("sync.list");
        assert_finished("sync.download");
    }

    #[tokio::test]
    async fn download_sync_files_offline_profile_skips_sync() {
        let dir = LauncherDirGuard::acquire("mandatory_sync_offline").await;
        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("configs")).unwrap();
        std::fs::write(base.join("configs/user.json"), b"mine").unwrap();

        let state = Mutex::new(GlobalState {
            project_config: ProjectConfig {
                project_name: "Cordelia".to_string(),
                online: false,
                ..ProjectConfig::default()
            },
            ..GlobalState::default()
        });

        let report = download_sync_files("Cordelia".to_string(), &state)
            .await
            .expect("одиночный профиль");

        assert_eq!(report.total, 0);
        assert_eq!(
            std::fs::read(base.join("configs/user.json")).unwrap(),
            b"mine"
        );
    }

    #[tokio::test]
    async fn download_file_error_body_is_bounded() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_error_body").await;
        let padding = "x".repeat(2 * 1024 * 1024);
        server
            .mock("POST", "/v1/launcher/files/download")
            .with_status(500)
            .with_body(format!("boom-{padding}"))
            .create_async()
            .await;

        let dest = dir.project_dir("Cordelia").join("mods/a.jar");
        let error = download_file(http_client(), &dest, "mods/a.jar", &server.url())
            .await
            .expect_err("ошибка сервера должна пробрасываться");

        let rendered = error.to_string();
        assert!(
            !rendered.contains(&padding),
            "тело ошибки не должно попадать в сообщение целиком: {}",
            rendered.len()
        );
        assert!(
            rendered.contains("не прочитано"),
            "ошибка должна называть причину непрочитанного тела: {rendered}"
        );
        assert!(!dest.exists(), "файл назначения не должен появиться");
    }

    #[tokio::test]
    async fn download_all_files_retries_after_401_with_rotated_token() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_auth_retry").await;

        let fresh = b"fresh config".to_vec();

        let expired_list = server
            .mock("GET", "/v1/launcher/files/list")
            .match_header("authorization", "Bearer access-stale")
            .with_status(401)
            .with_body("expired")
            .create_async()
            .await;
        let refresh_mock = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-old"}).to_string(),
            ))
            .with_status(200)
            .with_body(rotation_payload("access-2", "tok-new"))
            .create_async()
            .await;
        let rotated_list = server
            .mock("GET", "/v1/launcher/files/list")
            .match_header("authorization", "Bearer access-2")
            .with_status(200)
            .with_body(json!({"configs/settings.json": sha1_hex(&fresh)}).to_string())
            .create_async()
            .await;
        let download_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_header("authorization", "Bearer access-2")
            .with_status(200)
            .with_body(fresh.clone())
            .create_async()
            .await;

        seed_online_project("Cordelia", &server.url()).await;
        storage::save_fallback("Cordelia", "tester", "refresh_token", "tok-old")
            .expect("сохранение refresh-токена");

        let state = state_with_server(&server.url(), "access-stale");

        let report = download_all_files("Cordelia".to_string(), &state)
            .await
            .expect("синхронизация после ротации токена");

        assert_eq!(report.downloaded, 1);
        assert!(!report.skipped);
        assert_eq!(
            std::fs::read(dir.project_dir("Cordelia").join("configs/settings.json")).unwrap(),
            fresh
        );
        assert_eq!(
            state
                .lock()
                .await
                .session
                .as_ref()
                .expect("сессия")
                .access_token,
            "access-2",
            "токен сессии должен обновиться после ротации"
        );
        assert_eq!(
            storage::get_credential("Cordelia", "tester", "refresh_token")
                .await
                .expect("токен хранилища"),
            "tok-new",
            "refresh-токен должен перезаписаться ротацией"
        );

        expired_list.assert_async().await;
        refresh_mock.assert_async().await;
        rotated_list.assert_async().await;
        download_mock.assert_async().await;

        wipe_project_credentials("Cordelia", &["tester".to_string()])
            .await
            .expect("очистка хранилища");
    }

    #[tokio::test]
    async fn download_file_overwrites_existing_content() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_overwrite").await;
        server
            .mock("POST", "/v1/launcher/files/download")
            .with_status(200)
            .with_body("fresh")
            .create_async()
            .await;

        let dest = dir.project_dir("Cordelia").join("mods/a.jar");
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(&dest, b"old").unwrap();

        download_file(http_client(), &dest, "mods/a.jar", &server.url())
            .await
            .expect("скачивание");

        assert_eq!(std::fs::read(&dest).unwrap(), b"fresh");
    }

    async fn mock_download_body(server: &mut Server, body: Vec<u8>) {
        server
            .mock("POST", "/v1/launcher/files/download")
            .with_status(200)
            .with_body(body)
            .create_async()
            .await;
    }

    async fn verify_download(
        server: &Server,
        dir: &LauncherDirGuard,
        expected: Option<&str>,
    ) -> Result<(), anyhow::Error> {
        let dest = dir.project_dir("Cordelia").join("mods/a.jar");
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();

        download_and_verify(
            &build_auth_client("test-token").expect("клиент"),
            &dest,
            "mods/a.jar",
            &server.url(),
            expected,
        )
        .await
    }

    #[tokio::test]
    async fn download_and_verify_keeps_file_with_matching_hash() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_hash_ok").await;
        let body = b"good bytes".to_vec();
        mock_download_body(&mut server, body.clone()).await;

        verify_download(&server, &dir, Some(&sha1_hex(&body)))
            .await
            .expect("скачивание с проверкой хеша");

        let dest = dir.project_dir("Cordelia").join("mods/a.jar");
        assert_eq!(std::fs::read(&dest).unwrap(), body);
    }

    #[tokio::test]
    async fn download_and_verify_deletes_file_with_mismatched_hash() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_hash_bad").await;
        mock_download_body(&mut server, b"corrupt bytes".to_vec()).await;

        let result = verify_download(
            &server,
            &dir,
            Some("0000000000000000000000000000000000000000"),
        )
        .await;

        assert!(result.is_err(), "битая загрузка должна быть ошибкой");
        assert!(
            !dir.project_dir("Cordelia").join("mods/a.jar").exists(),
            "файл с неверным хешем должен быть удалён"
        );
    }

    fn state_with_sync_folders(server_url: &str, folders: &[&str]) -> Mutex<GlobalState> {
        super::state_with_folders(server_url, folders, &[])
    }

    #[tokio::test]
    async fn download_sync_files_removes_extra_in_sync_folders_and_keeps_outside() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_folders_clean").await;
        let _capture = test_capture::CaptureGuard::new();

        let mod_jar = b"mod jar".to_vec();
        let fresh_config = b"fresh config".to_vec();
        let list_mock = mock_sync_page(
            &mut server,
            0,
            json!({
                "mods/a.jar": sha1_hex(&mod_jar),
                "configs/a.json": sha1_hex(&fresh_config),
            }),
            Some("2"),
        )
        .await;
        let changed_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_body(Matcher::PartialJsonString(
                json!({"url": "configs/a.json"}).to_string(),
            ))
            .with_status(200)
            .with_body(fresh_config.clone())
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("mods")).unwrap();
        std::fs::create_dir_all(base.join("configs/nested")).unwrap();
        std::fs::write(base.join("mods/a.jar"), &mod_jar).unwrap();
        std::fs::write(base.join("mods/extra.jar"), b"extra mod").unwrap();
        std::fs::write(base.join("configs/a.json"), b"stale").unwrap();
        std::fs::write(base.join("configs/nested/extra.json"), b"extra cfg").unwrap();
        std::fs::write(base.join("options.txt"), b"fov:90").unwrap();

        let state = state_with_sync_folders(&server.url(), &["mods", "configs"]);
        let report = download_sync_files("Cordelia".to_string(), &state)
            .await
            .expect("полная синхронизация папок");

        assert_eq!(report.total, 2);
        assert_eq!(report.downloaded, 1);
        assert_eq!(std::fs::read(base.join("mods/a.jar")).unwrap(), mod_jar);
        assert_eq!(
            std::fs::read(base.join("configs/a.json")).unwrap(),
            fresh_config
        );
        assert!(
            !base.join("mods/extra.jar").exists(),
            "лишний мод в syncFolders удаляется"
        );
        assert!(
            !base.join("configs/nested/extra.json").exists(),
            "лишний вложенный файл в syncFolders удаляется"
        );
        assert_eq!(
            std::fs::read(base.join("options.txt")).unwrap(),
            b"fov:90",
            "файл вне syncFolders не трогается"
        );
        list_mock.assert_async().await;
        changed_mock.assert_async().await;
        assert_finished("sync.list");
        assert_finished("sync.download");
        assert_finished("sync.clean");
    }

    #[tokio::test]
    async fn download_sync_files_empty_sync_folders_skips_sync_and_keeps_files() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_empty_folders").await;
        let _capture = test_capture::CaptureGuard::new();
        let no_list = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .expect(0)
            .with_status(200)
            .with_body("{}")
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("mods")).unwrap();
        std::fs::write(base.join("mods/user.jar"), b"mine").unwrap();

        let state = state_with_sync_folders(&server.url(), &[]);
        let report = download_sync_files("Cordelia".to_string(), &state)
            .await
            .expect("пустой syncFolders");

        assert_eq!(report.total, 0);
        assert_eq!(std::fs::read(base.join("mods/user.jar")).unwrap(), b"mine");
        no_list.assert_async().await;
        assert_finished("sync.list");
        assert_finished("sync.download");
        assert_finished("sync.clean");
    }

    #[tokio::test]
    async fn download_sync_files_download_error_skips_cleanup_and_keeps_files() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_download_fail").await;
        let _capture = test_capture::CaptureGuard::new();
        let fresh = b"fresh".to_vec();
        let list_mock = mock_sync_page(
            &mut server,
            0,
            json!({"mods/a.jar": sha1_hex(&fresh)}),
            Some("1"),
        )
        .await;
        let failed_download = server
            .mock("POST", "/v1/launcher/files/download")
            .expect_at_least(1)
            .with_status(500)
            .with_body("boom")
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("mods")).unwrap();
        std::fs::write(base.join("mods/a.jar"), b"stale").unwrap();
        std::fs::write(base.join("mods/extra.jar"), b"extra").unwrap();

        let state = state_with_sync_folders(&server.url(), &["mods"]);
        let result = download_sync_files("Cordelia".to_string(), &state).await;

        assert!(result.is_err(), "ошибка загрузки должна прерывать синк");
        assert_eq!(std::fs::read(base.join("mods/a.jar")).unwrap(), b"stale");
        assert_eq!(
            std::fs::read(base.join("mods/extra.jar")).unwrap(),
            b"extra",
            "при ошибке загрузки очистка не запускается"
        );
        list_mock.assert_async().await;
        failed_download.assert_async().await;
        assert_failed("sync.download");
        assert!(
            launch_terminals("sync.clean").is_empty(),
            "шаг очистки не должен открываться после ошибки загрузки"
        );
    }

    #[tokio::test]
    async fn download_sync_files_missing_endpoint_keeps_sync_folder_files() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_404_folder").await;
        let _capture = test_capture::CaptureGuard::new();
        let list_mock = server
            .mock("GET", "/v1/launcher/files/sync")
            .match_query(Matcher::Any)
            .with_status(404)
            .with_body("not found")
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("mods")).unwrap();
        std::fs::write(base.join("mods/extra.jar"), b"mine").unwrap();

        let state = state_with_sync_folders(&server.url(), &["mods"]);
        let report = download_sync_files("Cordelia".to_string(), &state)
            .await
            .expect("недоступный эндпоинт не ломает запуск");

        assert_eq!(report.total, 0);
        assert_eq!(std::fs::read(base.join("mods/extra.jar")).unwrap(), b"mine");
        list_mock.assert_async().await;
        assert_finished("sync.list");
        assert_finished("sync.download");
        assert_finished("sync.clean");
    }

    #[tokio::test]
    async fn download_all_files_keeps_user_files_in_additive_folders() {
        use crate::utils::step_events::test_capture;

        let MockEnv { dir, mut server } = MockEnv::acquire("files_additive_user").await;
        let _capture = test_capture::CaptureGuard::new();
        let fresh = b"fresh config".to_vec();
        let list_mock = server
            .mock("GET", "/v1/launcher/files/list")
            .with_status(200)
            .with_body(json!({"configs/a.json": sha1_hex(&fresh)}).to_string())
            .create_async()
            .await;
        let download_mock = server
            .mock("POST", "/v1/launcher/files/download")
            .match_body(Matcher::PartialJsonString(
                json!({"url": "configs/a.json"}).to_string(),
            ))
            .with_status(200)
            .with_body(fresh.clone())
            .create_async()
            .await;

        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("configs")).unwrap();
        std::fs::write(base.join("configs/a.json"), b"stale").unwrap();
        std::fs::write(base.join("configs/user.json"), b"mine").unwrap();

        let state = state_with_server(&server.url(), "test-token");
        let report = download_all_files("Cordelia".to_string(), &state)
            .await
            .expect("синхронизация обязательных файлов");

        assert_eq!(report.downloaded, 1);
        assert_eq!(std::fs::read(base.join("configs/a.json")).unwrap(), fresh);
        assert_eq!(
            std::fs::read(base.join("configs/user.json")).unwrap(),
            b"mine",
            "обязательные файлы не удаляют пользовательские файлы в папках"
        );
        list_mock.assert_async().await;
        download_mock.assert_async().await;
        assert_finished("files.list");
        assert_finished("files.download");
    }

    #[tokio::test]
    async fn download_and_verify_skips_check_without_expected_hash() {
        let MockEnv { dir, mut server } = MockEnv::acquire("files_no_hash").await;
        mock_download_body(&mut server, b"any bytes".to_vec()).await;

        verify_download(&server, &dir, None)
            .await
            .expect("скачивание без хеша");

        let dest = dir.project_dir("Cordelia").join("mods/a.jar");
        assert_eq!(std::fs::read(&dest).unwrap(), b"any bytes");
    }
}
