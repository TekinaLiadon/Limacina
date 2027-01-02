use anyhow::{Context, Result};
use futures::StreamExt;
use quick_xml::de::from_str;
use serde::de::DeserializeOwned;
use sha1::Sha1;
use std::future::Future;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::fs;
use walkdir::WalkDir;

use super::bandwidth;
use super::blocking;
use super::hex;
use super::http::{http_client, MAX_JSON_BODY_BYTES};
use crate::log_info;
use crate::state::launch_state::{cancellable, cancellable_with};
use crate::utils::errors::LauncherError;

static PART_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub struct DownloadHooks<'a> {
    pub cancel: Option<&'a AtomicBool>,
    pub on_progress: Option<&'a (dyn Fn(u64, u64) + Sync + 'a)>,
}

fn part_path(dest: &Path) -> PathBuf {
    let seq = PART_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut name = dest.as_os_str().to_os_string();
    name.push(format!(".{}.{}.part", std::process::id(), seq));
    PathBuf::from(name)
}

pub fn cleanup_part_files(root: &Path) -> u64 {
    let mut removed = 0u64;
    for entry in WalkDir::new(root)
        .into_iter()
        .filter_map(|entry| entry.ok())
    {
        let is_part = entry.file_type().is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("part"));
        if is_part && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

async fn fetch_response(url: &str) -> Result<reqwest::Response> {
    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }
    let response = cancellable(http_client().get(url).send())
        .await?
        .map_err(|e| {
            LauncherError::Download(format!("Не удалось выполнить запрос к {url}: {e:#}"))
        })?;
    let response = response
        .error_for_status()
        .map_err(|e| LauncherError::HttpStatus {
            status: e.status().map(|s| s.as_u16()).unwrap_or(0),
            message: format!("Сервер вернул ошибку для {url}: {e:#}"),
        })?;
    Ok(response)
}

pub async fn write_atomic(dest: &Path, content: &[u8]) -> Result<()> {
    let dest = dest.to_path_buf();
    let content = content.to_vec();
    blocking(
        &format!("Не удалось записать файл {dest:?}"),
        move || write_atomic_sync(&dest, &content),
    )
    .await?
}

pub fn write_atomic_sync(dest: &Path, content: &[u8]) -> Result<()> {
    write_content_atomic(dest, content, false)
}

pub fn write_atomic_sync_private(dest: &Path, content: &[u8]) -> Result<()> {
    write_content_atomic(dest, content, true)
}

fn write_content_atomic(dest: &Path, content: &[u8], private: bool) -> Result<()> {
    let tmp = part_path(dest);
    let result = write_content(&tmp, content, private).and_then(|()| {
        std::fs::rename(&tmp, dest)
            .map_err(|e| {
                LauncherError::DiskIo(format!("Не удалось переместить {tmp:?} в {dest:?}: {e:#}"))
            })
            .map_err(Into::into)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn write_content(path: &Path, content: &[u8], private: bool) -> Result<()> {
    if private {
        write_file_private(path, content)
    } else {
        write_file_sync(path, content)
    }
}

fn write_file_sync(path: &Path, content: &[u8]) -> Result<()> {
    let mut file = std::fs::File::create(path)
        .map_err(|e| LauncherError::DiskIo(format!("Не удалось создать файл {path:?}: {e:#}")))?;
    write_and_sync(&mut file, path, content, true)
}

fn write_and_sync(
    file: &mut std::fs::File,
    path: &Path,
    content: &[u8],
    chained: bool,
) -> Result<()> {
    let render_error = |e: std::io::Error| {
        if chained {
            format!("{e:#}")
        } else {
            format!("{e}")
        }
    };
    file.write_all(content).map_err(|e| {
        LauncherError::DiskIo(format!(
            "Не удалось записать файл {path:?}: {}",
            render_error(e)
        ))
    })?;
    file.sync_all().map_err(|e| {
        LauncherError::DiskIo(format!(
            "Не удалось синхронизировать {path:?} с диском: {}",
            render_error(e)
        ))
    })?;
    Ok(())
}

#[cfg(unix)]
fn write_file_private(path: &Path, content: &[u8]) -> Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| LauncherError::DiskIo(format!("Не удалось создать файл {path:?}: {e}")))?;
    write_and_sync(&mut file, path, content, false)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|e| {
        LauncherError::DiskIo(format!("Не удалось ограничить права файла {path:?}: {e}"))
    })?;
    Ok(())
}

#[cfg(not(unix))]
fn write_file_private(path: &Path, content: &[u8]) -> Result<()> {
    write_file_sync(path, content)
}

pub async fn read_to_string_opt(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path).await {
        Ok(content) => Ok(Some(content)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("Не удалось прочитать {:?}", path)),
    }
}

pub async fn download_file(url: &str, dest: &Path) -> Result<()> {
    download_file_limited(url, dest, None).await
}

pub async fn download_file_limited(url: &str, dest: &Path, max_bytes: Option<u64>) -> Result<()> {
    download_file_inner(url, dest, max_bytes, DownloadHooks::default()).await
}

pub async fn download_file_with_hooks(
    url: &str,
    dest: &Path,
    hooks: DownloadHooks<'_>,
) -> Result<()> {
    download_file_inner(url, dest, None, hooks).await
}

async fn download_file_inner(
    url: &str,
    dest: &Path,
    max_bytes: Option<u64>,
    hooks: DownloadHooks<'_>,
) -> Result<()> {
    let response = fetch_response(url).await?;
    write_stream_to_atomic_limited(response, dest, url, max_bytes, hooks).await?;
    Ok(())
}

pub async fn sha1_matches(dest: &Path, expected: &str) -> bool {
    if dest.is_file() {
        if let Ok(hash) = file_sha1(dest).await {
            return hash.eq_ignore_ascii_case(expected);
        }
    }
    false
}

pub(crate) async fn write_stream_to_atomic(
    response: reqwest::Response,
    dest: &Path,
    url: &str,
) -> Result<u64> {
    write_stream_to_atomic_limited(response, dest, url, None, DownloadHooks::default()).await
}

pub(crate) async fn write_stream_to_atomic_limited(
    response: reqwest::Response,
    dest: &Path,
    url: &str,
    max_bytes: Option<u64>,
    hooks: DownloadHooks<'_>,
) -> Result<u64> {
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| {
            LauncherError::DiskIo(format!("Не удалось создать директорию для {dest:?}: {e:#}"))
        })?;
    }

    let tmp = part_path(dest);
    let result = async {
        let mut file = tokio::fs::File::create(&tmp).await.map_err(|e| {
            LauncherError::DiskIo(format!("Не удалось создать файл во {tmp:?}: {e:#}"))
        })?;
        let total_bytes =
            stream_response_to_writer(response, url, max_bytes, &mut file, hooks).await?;
        file.sync_all().await.map_err(|e| {
            LauncherError::DiskIo(format!(
                "Не удалось синхронизировать {tmp:?} с диском: {e:#}"
            ))
        })?;
        drop(file);
        Ok::<u64, anyhow::Error>(total_bytes)
    }
    .await;

    match result {
        Ok(total_bytes) => match tokio::fs::rename(&tmp, dest).await {
            Ok(()) => Ok(total_bytes),
            Err(e) => {
                let _ = tokio::fs::remove_file(&tmp).await;
                Err(LauncherError::DiskIo(format!(
                    "Не удалось переместить {tmp:?} в {dest:?}: {e:#}"
                ))
                .into())
            }
        },
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            Err(e)
        }
    }
}

async fn stream_response_to_writer<W>(
    response: reqwest::Response,
    url: &str,
    max_bytes: Option<u64>,
    writer: &mut W,
    hooks: DownloadHooks<'_>,
) -> Result<u64>
where
    W: tokio::io::AsyncWrite + Unpin + Send,
{
    use tokio::io::AsyncWriteExt;

    let total = response.content_length().unwrap_or(0);
    let mut stream = response.bytes_stream();
    let mut total_bytes: u64 = 0;
    loop {
        if hooks
            .cancel
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
            || crate::state::launch_state::is_launch_cancelled()
        {
            return Err(LauncherError::Cancelled.into());
        }
        let next = cancellable_with(stream.next(), hooks.cancel).await?;
        let Some(item) = next else { break };
        let chunk = item.map_err(|e| {
            LauncherError::Download(format!("Ошибка чтения потока при скачивании {url}: {e:#}"))
        })?;
        cancellable_with(bandwidth::acquire(chunk.len() as u64), hooks.cancel).await?;
        total_bytes += chunk.len() as u64;
        if total_bytes > max_bytes.unwrap_or(u64::MAX) {
            return Err(LauncherError::SizeLimit(format!(
                "{url}: получено {total_bytes} байт, ожидалось не более {}",
                max_bytes.unwrap_or(u64::MAX)
            ))
            .into());
        }
        writer.write_all(&chunk).await.map_err(|e| {
            LauncherError::DiskIo(format!("Ошибка записи при скачивании {url}: {e:#}"))
        })?;
        if let Some(on_progress) = hooks.on_progress {
            on_progress(total_bytes, total);
        }
    }
    Ok(total_bytes)
}

pub async fn download_json<T: DeserializeOwned>(url: Option<&str>, dest: &Path) -> Result<T> {
    let mut attempted_refetch = false;

    loop {
        if crate::state::launch_state::is_launch_cancelled() {
            return Err(LauncherError::Cancelled.into());
        }
        if let Some(url_json) = url {
            if !dest.exists() {
                let response = fetch_response(url_json).await?;
                write_stream_to_atomic(response, dest, url_json).await?;
            }
        }

        let outcome = match fs::read_to_string(dest).await {
            Ok(content) => match serde_json::from_str::<T>(&content) {
                Ok(json) => Ok(json),
                Err(e) => Err(LauncherError::ManifestParse(format!(
                    "Некорректный кэш манифеста {dest:?}: {e:#}"
                ))
                .into()),
            },
            Err(e) => Err(LauncherError::DiskIo(format!(
                "Не удалось прочитать кэш манифеста {dest:?}: {e:#}"
            ))
            .into()),
        };

        match outcome {
            Ok(json) => return Ok(json),
            Err(_) if url.is_some() && !attempted_refetch => {
                let _ = fs::remove_file(dest).await;
                attempted_refetch = true;
                continue;
            }
            Err(e) => return Err(e),
        }
    }
}

pub const XML_BODY_LIMIT: u64 = MAX_JSON_BODY_BYTES;

pub async fn download_xml<T: DeserializeOwned>(url: &str) -> Result<T> {
    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }
    let response = fetch_response(url).await?;
    let body = read_body_through_bucket(response, url, Some(XML_BODY_LIMIT)).await?;
    let xml = String::from_utf8(body).map_err(|e| {
        LauncherError::Download(format!("Некорректная кодировка ответа от {url}: {e}"))
    })?;
    let xml_struct: T = from_str(&xml).map_err(|e| {
        LauncherError::ManifestParse(format!("Не удалось разобрать XML от {url}: {e:#}"))
    })?;
    Ok(xml_struct)
}

async fn read_body_through_bucket(
    response: reqwest::Response,
    url: &str,
    max_bytes: Option<u64>,
) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    stream_response_to_writer(
        response,
        url,
        max_bytes,
        &mut body,
        DownloadHooks::default(),
    )
    .await?;
    Ok(body)
}

pub async fn download_and_verify_with<F, Fut>(
    dest: &Path,
    expected_sha1: Option<&str>,
    precheck: bool,
    fetch: F,
) -> Result<bool>
where
    F: FnOnce(PathBuf) -> Fut,
    Fut: Future<Output = Result<()>>,
{
    let expected = expected_sha1.filter(|hash| !hash.is_empty());

    if precheck && dest.exists() {
        let intact = match expected {
            Some(hash) => sha1_matches(dest, hash).await,
            None => false,
        };
        if intact {
            return Ok(false);
        }
        log_info!("[download] Файл {dest:?} отличается от ожидаемого, перекачивается");
    }

    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }

    let staging = part_path(dest);
    let _ = tokio::fs::remove_file(&staging).await;
    fetch(staging.clone()).await?;

    if crate::state::launch_state::is_launch_cancelled() {
        let _ = tokio::fs::remove_file(&staging).await;
        return Err(LauncherError::Cancelled.into());
    }

    if let Some(expected) = expected {
        let actual = file_sha1(&staging).await.map_err(|e| {
            LauncherError::DiskIo(format!(
                "Не удалось вычислить хеш скачанного файла {dest:?}: {e:#}"
            ))
        })?;
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = tokio::fs::remove_file(&staging).await;
            return Err(LauncherError::HashMismatch(format!(
                "{dest:?} (ожидается {expected}, получен {actual})"
            ))
            .into());
        }
    }

    if let Some(parent) = dest.parent() {
        if let Err(e) = tokio::fs::create_dir_all(parent).await {
            let _ = tokio::fs::remove_file(&staging).await;
            return Err(LauncherError::DiskIo(format!(
                "Не удалось создать директорию для {dest:?}: {e:#}"
            ))
            .into());
        }
    }
    if let Err(e) = tokio::fs::rename(&staging, dest).await {
        let _ = tokio::fs::remove_file(&staging).await;
        return Err(LauncherError::DiskIo(format!(
            "Не удалось переместить {staging:?} в {dest:?}: {e:#}"
        ))
        .into());
    }
    Ok(true)
}

fn hash_file_blocking<D: sha1::Digest>(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| LauncherError::DiskIo(format!("Не удалось открыть {path:?}: {e:#}")))?;
    let mut hasher = D::new();
    let mut buffer = [0u8; 8192];

    loop {
        let bytes_read = file
            .read(&mut buffer)
            .map_err(|e| LauncherError::DiskIo(format!("Ошибка чтения файла {path:?}: {e:#}")))?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }

    Ok(hex::digest_hex(hasher.finalize()))
}

async fn file_hash<D: sha1::Digest + Send + 'static>(path: &Path) -> Result<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || hash_file_blocking::<D>(&path))
        .await
        .map_err(|e| LauncherError::Download(format!("Ошибка при вычислении хеша: {e:#}")))?
}

pub async fn file_sha1(path: &Path) -> Result<String> {
    file_hash::<Sha1>(path).await
}

pub async fn file_sha256(path: &Path) -> Result<String> {
    file_hash::<sha2::Sha256>(path).await
}

pub async fn file_sha512(path: &Path) -> Result<String> {
    file_hash::<sha2::Sha512>(path).await
}

#[cfg(test)]
mod tests;
