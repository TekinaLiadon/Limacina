use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use reqwest::header::HeaderMap;

use crate::log_info;
use crate::utils::http::retry_after_seconds;

const DEFAULT_REQUESTS_PER_SEC: f64 = 8.0;
const DEFAULT_BURST: f64 = 12.0;
const MAX_RETRY_AFTER: Duration = Duration::from_secs(60);
const MIN_RETRY_AFTER: Duration = Duration::from_secs(1);

struct PacerState {
    rate_per_sec: f64,
    burst: f64,
    tokens: f64,
    last_refill: Instant,
    paused_until: Option<Instant>,
    unlimited: bool,
}

impl PacerState {
    fn new(rate_per_sec: f64, burst: f64, unlimited: bool) -> Self {
        Self {
            rate_per_sec,
            burst,
            tokens: burst,
            last_refill: Instant::now(),
            paused_until: None,
            unlimited,
        }
    }

    fn refill(&mut self, now: Instant) {
        let elapsed = now
            .saturating_duration_since(self.last_refill)
            .as_secs_f64();
        if elapsed <= 0.0 {
            return;
        }
        self.tokens = (self.tokens + elapsed * self.rate_per_sec).min(self.burst);
        self.last_refill = now;
    }

    fn reserve(&mut self, now: Instant) -> Duration {
        if self.unlimited || self.rate_per_sec <= 0.0 {
            return Duration::ZERO;
        }
        if let Some(paused_until) = self.paused_until {
            if paused_until > now {
                return paused_until - now;
            }
            self.paused_until = None;
        }
        self.refill(now);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            return Duration::ZERO;
        }
        let missing = 1.0 - self.tokens;
        Duration::from_secs_f64(missing / self.rate_per_sec)
    }

    fn pause_at(&mut self, now: Instant, delay: Duration) {
        let delay = delay.clamp(MIN_RETRY_AFTER, MAX_RETRY_AFTER);
        let deadline = now + delay;
        self.paused_until = Some(match self.paused_until {
            Some(current) if current > deadline => current,
            _ => deadline,
        });
    }
}

static PACER: OnceLock<Mutex<PacerState>> = OnceLock::new();

fn global() -> &'static Mutex<PacerState> {
    PACER.get_or_init(|| {
        log_info!(
            "[rate-limit] Пейсер запросов к лаунчер-серверу: {} запросов/с, бёрст {}",
            DEFAULT_REQUESTS_PER_SEC,
            DEFAULT_BURST
        );
        Mutex::new(PacerState::new(
            DEFAULT_REQUESTS_PER_SEC,
            DEFAULT_BURST,
            cfg!(test),
        ))
    })
}

pub(crate) async fn acquire() {
    loop {
        let wait = {
            let mut guard = global().lock().unwrap_or_else(|e| e.into_inner());
            guard.reserve(Instant::now())
        };
        if wait.is_zero() {
            return;
        }
        tokio::time::sleep(wait).await;
    }
}

pub(crate) fn pause_for(delay: Duration) {
    let delay = delay.clamp(MIN_RETRY_AFTER, MAX_RETRY_AFTER);
    let mut guard = global().lock().unwrap_or_else(|e| e.into_inner());
    guard.pause_at(Instant::now(), delay);
    log_info!(
        "[rate-limit] Сервер лаунчера запросил паузу запросов на {} с",
        delay.as_secs()
    );
}

pub(crate) fn retry_after_delay(headers: &HeaderMap) -> Option<Duration> {
    let seconds = retry_after_seconds(headers)?;
    Some(Duration::from_secs(seconds).clamp(MIN_RETRY_AFTER, MAX_RETRY_AFTER))
}

pub(crate) fn register_server_throttle(status: u16, headers: &HeaderMap) {
    if status != 429 {
        return;
    }
    let Some(delay) = retry_after_delay(headers) else {
        return;
    };
    pause_for(delay);
}

#[cfg(test)]
pub(crate) fn paused_seconds_for_tests() -> Option<u64> {
    let guard = global().lock().unwrap_or_else(|e| e.into_inner());
    guard
        .paused_until
        .and_then(|deadline| deadline.checked_duration_since(Instant::now()))
        .map(|left| left.as_secs())
}

#[cfg(test)]
pub(crate) fn clear_pause_for_tests() {
    let mut guard = global().lock().unwrap_or_else(|e| e.into_inner());
    guard.paused_until = None;
}

#[cfg(test)]
mod tests;
