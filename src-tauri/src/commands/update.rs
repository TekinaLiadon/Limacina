use crate::log_info;
use crate::state::config::current_project_config;
use crate::state::dto::GlobalState;
use crate::updater::{
    compare_with_current, get_launcher_versions_for_platform, is_timeout_error, updater_builder,
    updater_pubkey, UpdateInfo, UpdateRelease, STARTUP_CHECK_TIMEOUT,
};
use crate::utils::errors::LauncherError;
use crate::utils::http::{read_body_capped, with_launcher_id};
use crate::utils::tauri_err::CommandResult;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::AppHandle;
use tauri::State;
use tokio::sync::Mutex;

const STATUS_REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const HEALTH_BODY_LIMIT: u64 = 64 * 1024;
const PING_TIMEOUT: Duration = Duration::from_secs(5);
const APPLY_CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const APPLY_CHECK_TIMEOUT_MESSAGE: &str =
    "Проверка обновлений прервана: истекло время ожидания ответа сервера";
const APPLY_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
const APPLY_DOWNLOAD_TIMEOUT_MESSAGE: &str =
    "Скачивание обновления прервано: истекло время ожидания";

static APPLY_UPDATE_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
struct UpdateApplyGuard;

impl Drop for UpdateApplyGuard {
    fn drop(&mut self) {
        APPLY_UPDATE_IN_PROGRESS.store(false, Ordering::Relaxed);
    }
}

fn begin_apply_update() -> Result<UpdateApplyGuard> {
    if APPLY_UPDATE_IN_PROGRESS.swap(true, Ordering::Relaxed) {
        return Err(LauncherError::Update(
            "Обновление уже устанавливается, дождитесь завершения".to_string(),
        )
        .into());
    }
    Ok(UpdateApplyGuard)
}

fn ensure_not_current(requested: &str, current_version: &str) -> Result<()> {
    if requested == current_version {
        log_info!("Версия v{} уже установлена", requested);
        bail!(LauncherError::Update(format!(
            "Версия v{} уже установлена",
            requested
        )));
    }
    Ok(())
}

fn resolve_target_version(requested: &str, releases: &[UpdateRelease]) -> Result<String> {
    if !releases.iter().any(|release| release.version == requested) {
        log_info!("Версия v{} отсутствует на сервере", requested);
        return Err(anyhow::Error::new(LauncherError::UpdateVersionMissing(
            requested.to_string(),
        )));
    }
    Ok(requested.to_string())
}

enum AutoDecision {
    NoUpdate,
    NotNewer(String),
    Target(String),
}

fn decide_auto_target(offered: Option<&str>, current_version: &str) -> AutoDecision {
    let Some(offered) = offered else {
        return AutoDecision::NoUpdate;
    };
    if !compare_with_current(offered, current_version) {
        return AutoDecision::NotNewer(offered.to_string());
    }
    AutoDecision::Target(offered.to_string())
}

fn ensure_server_release_matches(actual: &str, expected: &str) -> Result<()> {
    if actual != expected {
        bail!(LauncherError::Update(format!(
            "Сервер вернул релиз v{} вместо v{}",
            actual, expected
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct ServerStatus {
    pub online: u32,
    pub max: u32,
    pub version: String,
}

fn build_updater(
    app: &AppHandle,
    version: Option<&str>,
    timeout: Option<Duration>,
    what: &str,
) -> Result<tauri_plugin_updater::Updater> {
    let builder = updater_builder(app, version)?;
    let builder = match timeout {
        Some(timeout) => builder.timeout(timeout),
        None => builder,
    };
    builder
        .build()
        .with_context(|| format!("Не удалось инициализировать {what}"))
}

async fn with_timeout<T>(
    timeout: Duration,
    message: &str,
    fut: impl Future<Output = Result<T>>,
) -> Result<T> {
    match tokio::time::timeout(timeout, fut).await {
        Ok(result) => result,
        Err(_) => bail!(LauncherError::Update(message.to_string())),
    }
}

#[tauri::command]
pub async fn get_server_status(
    state: State<'_, Mutex<GlobalState>>,
) -> CommandResult<ServerStatus> {
    let config = current_project_config(state.inner()).await?;
    if !config.online {
        return Err(LauncherError::OfflineProfile(
            "статус доступен только в серверных профилях".to_string(),
        )
        .into());
    }
    let server_url = config
        .resolved_server_url()
        .ok_or(LauncherError::ServerUrlMissing)?;
    let url = format!("{server_url}/v1/common/status");
    let request = with_launcher_id(
        crate::utils::http::http_client()
            .get(&url)
            .timeout(STATUS_REQUEST_TIMEOUT),
    );
    let status: ServerStatus = LauncherError::classify(
        crate::utils::http::request_json(
            request,
            "Не удалось подключиться к серверу статуса",
            "Не удалось разобрать статус игрового сервера",
        )
        .await,
        LauncherError::LauncherServer,
    )?;
    Ok(status)
}

async fn probe_launcher_server(server_url: &str, timeout: Duration) -> bool {
    let url = format!("{server_url}/v1/launcher/health");
    let request = with_launcher_id(crate::utils::http::http_client().get(&url).timeout(timeout));
    let response = match request.send().await {
        Ok(response) => response,
        Err(e) => {
            log_info!("Сервер лаунчера недоступен: {}", e);
            return false;
        }
    };
    let status = response.status();
    crate::utils::launcher_rate_limit::register_server_throttle(
        status.as_u16(),
        response.headers(),
    );
    if !status.is_success() {
        log_info!("Сервер лаунчера недоступен: HTTP {}", status.as_u16());
        return false;
    }
    match read_body_capped(response, &url, HEALTH_BODY_LIMIT).await {
        Ok(_) => true,
        Err(e) => {
            log_info!("Сервер лаунчера недоступен: {}", e);
            false
        }
    }
}

#[tauri::command]
pub async fn ping_launcher_server(state: State<'_, Mutex<GlobalState>>) -> CommandResult<bool> {
    let server_url = state.lock().await.project_config.resolved_server_url();
    let Some(server_url) = server_url else {
        return Ok(false);
    };
    Ok(probe_launcher_server(&server_url, PING_TIMEOUT).await)
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> CommandResult<Option<UpdateInfo>> {
    if crate::utils::env_info::is_offline_build() {
        log_info!("Офлайн-сборка, проверка обновлений пропущена");
        return Ok(None);
    }
    if cfg!(debug_assertions) {
        log_info!("Режим разработки, проверка обновлений пропущена");
        return Ok(None);
    }
    if updater_pubkey(&app).is_none() {
        log_info!("Обновления отключены: не задан plugins.updater.pubkey, проверка пропущена");
        return Ok(None);
    }
    let result = async {
        let updater = build_updater(
            &app,
            None,
            Some(STARTUP_CHECK_TIMEOUT),
            "проверку обновлений",
        )?;
        match updater.check().await {
            Ok(Some(update)) => Ok(Some(UpdateInfo {
                version: update.version,
            })),
            Ok(None) => Ok(None),
            Err(e) => {
                let e = anyhow::Error::new(e);
                if is_timeout_error(&e) {
                    log_info!("Проверка обновлений прервана по таймауту, пропуск");
                    Ok(None)
                } else {
                    Err(e.context("Не удалось проверить обновления"))
                }
            }
        }
    }
    .await;

    Ok(LauncherError::classify(result, LauncherError::Update)?)
}

#[tauri::command]
pub async fn get_launcher_versions() -> CommandResult<Vec<UpdateRelease>> {
    let result = get_launcher_versions_for_platform().await;

    Ok(LauncherError::classify(result, LauncherError::Update)?)
}

#[tauri::command]
pub async fn apply_update_cmd(app: AppHandle, version: Option<String>) -> CommandResult<()> {
    if cfg!(debug_assertions) {
        log_info!("Режим разработки, скачивание и применение обновления пропущено");
        return Ok(());
    }
    let _apply_guard = begin_apply_update()?;

    let current_version = app.package_info().version.to_string();

    let result = async {
        let target_version = match version {
            Some(v) => {
                ensure_not_current(&v, &current_version)?;
                let releases = get_launcher_versions_for_platform().await?;
                resolve_target_version(&v, &releases)?
            }
            None => {
                log_info!("Текущая версия: v{}", current_version);
                let updater = build_updater(&app, None, None, "проверку обновлений")?;
                let check = with_timeout(
                    APPLY_CHECK_TIMEOUT,
                    APPLY_CHECK_TIMEOUT_MESSAGE,
                    async { updater.check().await.context("Не удалось проверить обновления") },
                )
                .await?;
                match decide_auto_target(check.map(|update| update.version).as_deref(), &current_version)
                {
                    AutoDecision::Target(target) => {
                        log_info!("Сервер предлагает обновление до v{}", target);
                        target
                    }
                    AutoDecision::NotNewer(offered) => {
                        log_info!(
                            "Сервер предлагает v{}, но она не новее текущей v{}, обновление пропущено",
                            offered,
                            current_version
                        );
                        return Ok(());
                    }
                    AutoDecision::NoUpdate => {
                        log_info!("Обновление не требуется");
                        return Ok(());
                    }
                }
            }
        };

        log_info!("Установка версии лаунчера v{}", target_version);

        let updater = build_updater(&app, Some(&target_version), None, "установку обновления")?;
        let update = with_timeout(
            APPLY_CHECK_TIMEOUT,
            APPLY_CHECK_TIMEOUT_MESSAGE,
            async {
                updater
                    .check()
                    .await
                    .with_context(|| format!("Не удалось получить релиз v{target_version}"))
            },
        )
        .await?
        .ok_or_else(|| anyhow::anyhow!("Сервер не отдал релиз v{target_version}"))?;

        ensure_server_release_matches(&update.version, &target_version)?;

        log_info!("Скачивание обновления v{}...", update.version);
        let bytes = with_timeout(
            APPLY_DOWNLOAD_TIMEOUT,
            APPLY_DOWNLOAD_TIMEOUT_MESSAGE,
            async {
                update
                    .download(|_chunk, _total| {}, || {})
                    .await
                    .context("Не удалось скачать обновление")
            },
        )
        .await?;

        log_info!("Обновление v{} скачано, установка...", update.version);
        update
            .install(bytes)
            .context("Не удалось установить обновление")?;

        log_info!("Обновление применено, перезапуск...");
        app.restart()
    }
    .await;

    Ok(LauncherError::classify(result, LauncherError::Update)?)
}

#[cfg(test)]
mod tests;
