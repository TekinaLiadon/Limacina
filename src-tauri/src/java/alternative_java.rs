use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::fs::create_dir_all;

use crate::java::{install_java_archive, remove_stale_archive, resolve_java_version};
use crate::utils::download_file::{
    download_file_with_hooks, file_sha256, file_sha512, DownloadHooks,
};
use crate::utils::env_info::{ensure_safe_relative_path, get_arch, get_current_os, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::http::{read_json_capped, MAX_JSON_BODY_BYTES};
use crate::utils::step_events::{StepChannel, StepHandle};
use crate::{log_err, log_info, step_try};

#[derive(Serialize, Clone)]
pub struct JavaDistribution {
    pub name: String,
    #[serde(rename = "apiParameter")]
    pub api_parameter: String,
}

#[derive(Deserialize)]
struct FoojayLinks {
    pkg_download_redirect: String,
    pkg_info_uri: String,
}

#[derive(Deserialize)]
struct FoojayPackageResult {
    archive_type: String,
    links: Option<FoojayLinks>,
}

#[derive(Deserialize)]
struct FoojayPackagesResponse {
    result: Vec<FoojayPackageResult>,
}

#[derive(Deserialize)]
struct FoojayPackageInfo {
    checksum: Option<String>,
    checksum_type: Option<String>,
}

#[derive(Deserialize)]
struct FoojayPackageInfoResponse {
    result: Vec<FoojayPackageInfo>,
}

fn is_supported_archive_type(archive_type: &str) -> bool {
    if cfg!(target_os = "windows") {
        archive_type == "zip"
    } else {
        archive_type == "tar.gz"
    }
}

pub fn get_java_distributions_list() -> Vec<JavaDistribution> {
    vec![
        JavaDistribution {
            name: "Zulu".to_string(),
            api_parameter: "zulu".to_string(),
        },
        JavaDistribution {
            name: "Temurin".to_string(),
            api_parameter: "temurin".to_string(),
        },
        JavaDistribution {
            name: "Corretto".to_string(),
            api_parameter: "corretto".to_string(),
        },
        JavaDistribution {
            name: "Liberica".to_string(),
            api_parameter: "liberica".to_string(),
        },
        JavaDistribution {
            name: "Semeru".to_string(),
            api_parameter: "semeru".to_string(),
        },
        JavaDistribution {
            name: "SAP Machine".to_string(),
            api_parameter: "sap_machine".to_string(),
        },
        JavaDistribution {
            name: "Oracle OpenJDK".to_string(),
            api_parameter: "oracle_open_jdk".to_string(),
        },
        JavaDistribution {
            name: "OpenLogic".to_string(),
            api_parameter: "openlogic".to_string(),
        },
        JavaDistribution {
            name: "Microsoft".to_string(),
            api_parameter: "microsoft".to_string(),
        },
        JavaDistribution {
            name: "Dragonwell".to_string(),
            api_parameter: "dragonwell".to_string(),
        },
        JavaDistribution {
            name: "JetBrains".to_string(),
            api_parameter: "jetbrains".to_string(),
        },
        JavaDistribution {
            name: "Kona".to_string(),
            api_parameter: "kona".to_string(),
        },
        JavaDistribution {
            name: "GraalVM CE".to_string(),
            api_parameter: "graalvm_community".to_string(),
        },
    ]
}

async fn foojay_json<T: DeserializeOwned>(
    request: reqwest::RequestBuilder,
    send_context: &str,
    parse_context: &str,
) -> Result<T> {
    let response = request
        .send()
        .await
        .map_err(|e| LauncherError::Java(format!("{send_context}: {e}")))?
        .error_for_status()
        .map_err(|e| LauncherError::Java(format!("Foojay API вернул ошибку: {e:#}")))?;
    let response_url = response.url().to_string();
    read_json_capped(response, &response_url, MAX_JSON_BODY_BYTES, parse_context)
        .await
        .map_err(|e| {
            if matches!(
                LauncherError::in_chain(&e),
                Some(LauncherError::SizeLimit(_) | LauncherError::Cancelled)
            ) {
                return e;
            }
            LauncherError::Java(format!("Не удалось распарсить {e}")).into()
        })
}

async fn fetch_package(
    client: &reqwest::Client,
    distribution: &str,
    version: &str,
    arch: &str,
    os: &str,
    package_type: &str,
) -> Result<Option<(String, String, String)>> {
    let url = reqwest::Url::parse_with_params(
        "https://api.foojay.io/disco/v3.0/packages",
        &[
            ("distribution", distribution),
            ("version", version),
            ("architecture", arch),
            ("operating_system", os),
            ("package_type", package_type),
            ("release_status", "ga"),
            ("latest", "per_version"),
            ("directly_downloadable", "true"),
        ],
    )
    .map_err(|e| LauncherError::Java(format!("Не удалось собрать запрос к Foojay API: {e}")))?;

    let packages: FoojayPackagesResponse = foojay_json(
        client.get(url),
        "Не удалось запросить пакеты у Foojay API",
        "ответ Foojay API",
    )
    .await?;

    let pkg = packages.result.into_iter().find_map(|p| {
        let links = p.links.as_ref()?;
        if is_supported_archive_type(&p.archive_type)
            && !links.pkg_download_redirect.is_empty()
            && !links.pkg_info_uri.is_empty()
        {
            Some((
                links.pkg_download_redirect.clone(),
                links.pkg_info_uri.clone(),
                p.archive_type.clone(),
            ))
        } else {
            None
        }
    });

    Ok(pkg)
}

async fn fetch_package_checksum(
    client: &reqwest::Client,
    pkg_info_uri: &str,
) -> Result<Option<(String, String)>> {
    let info: FoojayPackageInfoResponse = foojay_json(
        client.get(pkg_info_uri),
        "Не удалось запросить пакет у Foojay API",
        "сведения о пакете Foojay",
    )
    .await?;

    let package = info.result.into_iter().next().ok_or_else(|| {
        LauncherError::Java(format!(
            "Foojay API не вернул сведения о пакете {pkg_info_uri}"
        ))
    })?;

    let checksum = package.checksum.unwrap_or_default();
    if checksum.is_empty() {
        log_err!("[java] Foojay API не вернул контрольную сумму для {pkg_info_uri}");
        return Ok(None);
    }
    Ok(Some((checksum, package.checksum_type.unwrap_or_default())))
}

fn ensure_https_url(url: &str, what: &str) -> Result<()> {
    crate::utils::env_info::ensure_https_url(
        url,
        |_, error| LauncherError::Java(format!("Некорректный адрес {what}: {error}")).into(),
        |url| {
            LauncherError::Java(format!(
                "Скачивание {what} допускается только по https: {url}"
            ))
            .into()
        },
    )
}

async fn verify_archive_checksum(
    archive_path: &Path,
    checksum: &str,
    checksum_type: &str,
) -> Result<()> {
    let actual = match checksum_type.to_ascii_lowercase().as_str() {
        "sha256" => file_sha256(archive_path).await?,
        "sha512" => file_sha512(archive_path).await?,
        other => {
            return Err(LauncherError::Java(format!(
                "Неподдерживаемый тип контрольной суммы Foojay: {other}"
            ))
            .into())
        }
    };
    if actual.eq_ignore_ascii_case(checksum) {
        return Ok(());
    }
    let _ = tokio::fs::remove_file(archive_path).await;
    Err(LauncherError::HashMismatch(format!(
        "{archive_path:?} (ожидается {checksum}, получен {actual})"
    ))
    .into())
}

fn ensure_distribution_supported(distribution: &str) -> Result<()> {
    if get_java_distributions_list()
        .iter()
        .any(|d| d.api_parameter == distribution)
    {
        return Ok(());
    }
    Err(LauncherError::InvalidInput(format!("Неизвестный дистрибутив Java: {distribution}")).into())
}

const JAVA_ALT_DOWNLOAD_STEP: &str = "java.alt.download";
const JAVA_ALT_EXTRACT_STEP: &str = "java.alt.extract";
const PROGRESS_EMISSION_STEP: u64 = 1024 * 1024;

static CANCEL_FLAG: AtomicBool = AtomicBool::new(false);
static DOWNLOAD_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn cancel_alt_java_download() -> bool {
    let was_active = DOWNLOAD_ACTIVE.load(Ordering::Relaxed);
    CANCEL_FLAG.store(true, Ordering::Relaxed);
    was_active
}

pub async fn download_alt_java(
    distribution: &str,
    java_version: Option<&str>,
    mc_version: &str,
) -> Result<(PathBuf, String)> {
    if DOWNLOAD_ACTIVE
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(LauncherError::LaunchInProgress.into());
    }
    CANCEL_FLAG.store(false, Ordering::Relaxed);
    let result = download_alt_java_inner(distribution, java_version, mc_version).await;
    DOWNLOAD_ACTIVE.store(false, Ordering::Relaxed);
    result
}

async fn download_alt_java_inner(
    distribution: &str,
    java_version: Option<&str>,
    mc_version: &str,
) -> Result<(PathBuf, String)> {
    ensure_distribution_supported(distribution)?;

    let version = match java_version {
        Some(v) => v.to_string(),
        None => resolve_java_version(mc_version).await,
    };
    ensure_safe_relative_path(&version, "версии Java")?;

    let os = get_current_os();
    let arch = match get_arch()? {
        "x86_64" => "x64",
        other => other,
    };

    let os_foojay = match os {
        "osx" => "macos",
        other => other,
    };

    let client = crate::utils::http::http_client();

    let (download_url, pkg_info_uri, archive_type) =
        match fetch_package(client, distribution, &version, arch, os_foojay, "jre").await? {
            Some(result) => result,
            None => fetch_package(client, distribution, &version, arch, os_foojay, "jdk")
                .await?
                .ok_or_else(|| {
                    LauncherError::Java(
                        "Foojay API не вернул файлов для скачивания (ни JRE, ни JDK)".to_string(),
                    )
                })?,
        };

    ensure_https_url(&download_url, "архива Java")?;
    ensure_https_url(&pkg_info_uri, "сведений о пакете Foojay")?;
    let checksum = fetch_package_checksum(client, &pkg_info_uri).await?;

    let base_path = launcher_path(None)?;
    let java_parent = base_path.join("java").join(&version);

    let exe = download_and_install_alt_java(
        &CANCEL_FLAG,
        &download_url,
        checksum,
        &java_parent,
        distribution,
        &archive_type,
    )
    .await?;
    Ok((exe, version))
}

async fn download_and_install_alt_java(
    cancel: &AtomicBool,
    download_url: &str,
    checksum: Option<(String, String)>,
    java_parent: &Path,
    distribution: &str,
    archive_type: &str,
) -> Result<PathBuf> {
    let archive_path = java_parent.join(format!("archive_{distribution}.{archive_type}"));

    create_dir_all(java_parent)
        .await
        .with_context(|| format!("Не удалось создать папку Java {java_parent:?}"))?;
    remove_stale_archive(&archive_path).await?;

    log_info!("[java] Скачивание альтернативной Java {distribution}: {download_url}");
    let download_step =
        StepHandle::start_channel(StepChannel::Java, JAVA_ALT_DOWNLOAD_STEP, "Скачивание Java");
    let total_emitted = AtomicBool::new(false);
    let last_emitted = AtomicU64::new(0);
    let progress_step = download_step.clone();
    let emit_progress = move |downloaded: u64, total: u64| {
        let first = !total_emitted.swap(true, Ordering::Relaxed);
        if first {
            progress_step.set_total(total);
        }
        let reached_total = total > 0 && downloaded >= total;
        if !first
            && !reached_total
            && downloaded.saturating_sub(last_emitted.load(Ordering::Relaxed))
                < PROGRESS_EMISSION_STEP
        {
            return;
        }
        last_emitted.store(downloaded, Ordering::Relaxed);
        progress_step.set_current(downloaded);
    };
    let hooks = DownloadHooks {
        cancel: Some(cancel),
        on_progress: Some(&emit_progress),
    };

    let download_result = download_file_with_hooks(download_url, &archive_path, hooks).await;
    if let Err(error) = download_result {
        if cancel.load(Ordering::Relaxed) {
            log_info!("[java] Скачивание отменено пользователем");
        } else {
            log_err!("[java] Не удалось скачать архив Java с {download_url}: {error:#}");
        }
        download_step.fail(error.to_string());
        return Err(error);
    }

    if let Some((checksum, checksum_type)) = checksum {
        let checksum_result =
            verify_archive_checksum(&archive_path, &checksum, &checksum_type).await;
        if let Err(error) = checksum_result {
            log_err!("[java] Ошибка проверки контрольной суммы Java: {error:#}");
            download_step.fail(error.to_string());
            return Err(error);
        }
    }

    if cancel.load(Ordering::Relaxed) {
        let _ = tokio::fs::remove_file(&archive_path).await;
        log_info!("[java] Скачивание отменено пользователем");
        download_step.fail("Загрузка отменена");
        return Err(LauncherError::Cancelled.into());
    }

    download_step.finish(false);

    let extract_step =
        StepHandle::start_channel(StepChannel::Java, JAVA_ALT_EXTRACT_STEP, "Распаковка Java");
    let exe = step_try!(
        extract_step,
        install_java_archive(java_parent, &archive_path, distribution, Some(cancel)).await
    );
    extract_step.finish(false);
    log_info!(
        "[java] Альтернативная Java {distribution} установлена: {:?}",
        exe
    );
    Ok(exe)
}

#[cfg(test)]
mod tests;
