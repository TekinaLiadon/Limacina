use std::sync::Mutex;
use std::time::{Duration, Instant};

use tokio::time::sleep;

use crate::log_info;

const BYTES_PER_KB: u64 = 1024;

struct TokenBucket {
    rate_bytes_per_sec: u64,
    tokens: f64,
    last_refill: Instant,
}

static BUCKET: Mutex<Option<TokenBucket>> = Mutex::new(None);

pub fn set_limit(kbps: Option<u64>) {
    let rate = kbps.unwrap_or(0).saturating_mul(BYTES_PER_KB);
    let mut guard = BUCKET.lock().unwrap_or_else(|e| e.into_inner());

    if rate == 0 {
        if guard.take().is_some() {
            log_info!("Ограничение скорости скачивания отключено");
        }
        return;
    }

    match guard.as_mut() {
        Some(bucket) => {
            bucket.rate_bytes_per_sec = rate;
            bucket.tokens = bucket.tokens.min(rate as f64);
        }
        None => {
            *guard = Some(TokenBucket {
                rate_bytes_per_sec: rate,
                tokens: rate as f64,
                last_refill: Instant::now(),
            });
            log_info!(
                "Ограничение скорости скачивания: {} КБ/с",
                kbps.unwrap_or(0)
            );
        }
    }
}

pub async fn acquire(bytes: u64) {
    if bytes == 0 {
        return;
    }

    let wait_secs = {
        let mut guard = BUCKET.lock().unwrap_or_else(|e| e.into_inner());
        let Some(bucket) = guard.as_mut() else {
            return;
        };

        let now = Instant::now();
        let elapsed = now.duration_since(bucket.last_refill).as_secs_f64();
        if elapsed > 0.0 {
            bucket.tokens = (bucket.tokens + elapsed * bucket.rate_bytes_per_sec as f64)
                .min(bucket.rate_bytes_per_sec as f64);
            bucket.last_refill = now;
        }

        bucket.tokens -= bytes as f64;

        wait_secs_for(bucket.rate_bytes_per_sec, bucket.tokens)
    };

    if wait_secs > 0.0 {
        sleep(Duration::from_secs_f64(wait_secs)).await;
    }
}

fn wait_secs_for(rate_bytes_per_sec: u64, tokens: f64) -> f64 {
    if tokens >= 0.0 {
        return 0.0;
    }
    ((0.0 - tokens) / rate_bytes_per_sec as f64).max(0.001)
}

#[cfg(test)]
mod tests;
