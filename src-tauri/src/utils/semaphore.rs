use std::{future::Future, path::PathBuf, sync::Arc, time::Duration};

use anyhow::Error;
use futures::future::BoxFuture;
use tokio::{
    sync::Semaphore,
    time::{sleep, Instant},
};

use crate::state::launch_state::cancellable;
use crate::utils::errors::LauncherError;
use crate::{log_err, log_info};
pub(crate) const MAX_CONCURRENT_DOWNLOADS: usize = 15;
pub(crate) const MAX_RETRIES: usize = 4;

pub struct SemaphoreInfo {
    pub url: String,
    pub dest: PathBuf,
}

pub(crate) fn is_retryable_failure(error: &Error) -> bool {
    error.chain().any(|cause| {
        if let Some(typed) = cause.downcast_ref::<LauncherError>() {
            match typed {
                LauncherError::HttpStatus { status, .. } => *status >= 500 || *status == 429,
                LauncherError::Download(_) | LauncherError::LauncherServer(_) => true,
                _ => false,
            }
        } else if let Some(request_error) = cause.downcast_ref::<reqwest::Error>() {
            request_error.is_timeout()
                || request_error.is_connect()
                || request_error.is_body()
                || request_error.is_decode()
                || request_error.status().is_some_and(|status| {
                    let status = status.as_u16();
                    status >= 500 || status == 429
                })
        } else {
            false
        }
    })
}

fn jitter_fraction(url: &str, attempt: usize) -> f64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in url.as_bytes().iter().chain(attempt.to_le_bytes().iter()) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    f64::from((hash % 1000) as u16) / 1000.0
}

pub(crate) fn retry_delay(attempt: usize, url: &str) -> Duration {
    let base_ms = 1000_u64 * 2_u64.pow(attempt as u32);
    let scaled = 0.5 + 0.5 * jitter_fraction(url, attempt);
    Duration::from_millis((base_ms as f64 * scaled) as u64)
}

pub fn boxed_download_fn<F, Fut>(
    f: F,
) -> impl Fn(String, PathBuf) -> BoxFuture<'static, anyhow::Result<()>> + Send + Sync + 'static
where
    F: Fn(String, PathBuf) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
{
    move |url, dest| Box::pin(f(url, dest))
}

pub fn semaphore_core<F, Fut, C>(
    base_path: PathBuf,
    list: Vec<SemaphoreInfo>,
    download_fn: F,
    on_done: Option<C>,
) -> Vec<impl Future<Output = Result<(), Error>>>
where
    F: Fn(String, PathBuf) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), Error>> + Send + 'static,
    C: Fn(&str) + Send + Sync + 'static,
{
    let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_DOWNLOADS));
    let base_path = Arc::new(base_path);
    let download_fn = Arc::new(download_fn);
    let on_done = on_done.map(|f| Arc::new(f));
    let mut download_futures = Vec::new();

    for el in list {
        let sem = semaphore.clone();
        let path = base_path.join(&el.dest);
        let download_fn = download_fn.clone();
        let on_done = on_done.clone();

        download_futures.push(async move {
            let _permit = cancellable(sem.acquire_owned())
                .await?
                .map_err(|_| LauncherError::Download("Семафор скачивания закрыт".to_string()))?;
            let start_time = Instant::now();
            let mut attempt = 1usize;
            let final_result: Result<(), Error> = loop {
                if crate::state::launch_state::is_launch_cancelled() {
                    break Err(LauncherError::Cancelled.into());
                }
                match download_fn(el.url.clone(), path.clone()).await {
                    Ok(_) => {
                        log_info!("[semaphore] Успешно скачан: {}", el.url);
                        if let Some(ref cb) = on_done {
                            cb(&el.url);
                        }
                        break Ok(());
                    }
                    Err(e) if attempt < MAX_RETRIES && is_retryable_failure(&e) => {
                        log_err!(
                            "[semaphore] Ошибка скачивания {} (попытка {}/{}): {:?}",
                            el.url,
                            attempt,
                            MAX_RETRIES,
                            e
                        );

                        let delay = retry_delay(attempt, &el.url);
                        log_info!(
                            "[semaphore] Повтор через {} мс: {}",
                            delay.as_millis(),
                            el.url
                        );
                        if cancellable(sleep(delay)).await.is_err() {
                            break Err(LauncherError::Cancelled.into());
                        }
                        attempt += 1;
                    }

                    Err(e) => {
                        log_err!(
                            "[semaphore] Финальная ошибка скачивания {} (попытка {}/{}): {:?}",
                            el.url,
                            attempt,
                            MAX_RETRIES,
                            e
                        );
                        if attempt >= MAX_RETRIES {
                            break Err(e.context(format!(
                                "Не удалось скачать файл после {MAX_RETRIES} попыток"
                            )));
                        }
                        break Err(e);
                    }
                }
            };

            let elapsed = start_time.elapsed();
            let min_duration = Duration::from_millis(100);
            if elapsed < min_duration {
                sleep(min_duration - elapsed).await;
            }
            final_result
        });
    }
    download_futures
}

#[cfg(test)]
mod tests;
