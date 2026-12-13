use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, RETRY_AFTER};

use crate::log_info;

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
    let seconds = headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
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
mod tests {
    use super::{pause_for, register_server_throttle, retry_after_delay, PacerState};
    use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
    use std::time::{Duration, Instant};

    fn headers_with_retry_after(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            RETRY_AFTER,
            HeaderValue::from_str(value).expect("заголовок"),
        );
        headers
    }

    #[test]
    fn burst_is_spent_before_pacing_kicks_in() {
        let mut pacer = PacerState::new(2.0, 2.0, false);
        let now = Instant::now();

        assert!(pacer.reserve(now).is_zero(), "первый токен берётся сразу");
        assert!(pacer.reserve(now).is_zero(), "второй токен из запаса");

        let wait = pacer.reserve(now);
        assert!(
            wait >= Duration::from_millis(450) && wait <= Duration::from_millis(550),
            "третий запрос ждёт следующий токен при 2 запросах в секунду: {wait:?}"
        );
    }

    #[test]
    fn tokens_refill_over_time() {
        let mut pacer = PacerState::new(2.0, 1.0, false);
        let now = Instant::now();
        assert!(pacer.reserve(now).is_zero());
        assert!(!pacer.reserve(now).is_zero());

        let later = now + Duration::from_millis(500);
        assert!(
            pacer.reserve(later).is_zero(),
            "через полсекунды при 2 запросах в секунду токен восстанавливается"
        );
    }

    #[test]
    fn pause_blocks_acquisition_even_with_full_burst() {
        let mut pacer = PacerState::new(100.0, 100.0, false);
        let now = Instant::now();
        pacer.pause_at(now, Duration::from_secs(2));

        let wait = pacer.reserve(now + Duration::from_millis(50));
        assert!(
            wait >= Duration::from_millis(1940) && wait <= Duration::from_millis(1960),
            "пауза перекрывает наличие токенов: {wait:?}"
        );
        assert!(
            pacer.reserve(now + Duration::from_millis(2050)).is_zero(),
            "после истечения паузы запрос проходит"
        );
    }

    #[test]
    fn longer_pause_wins_over_shorter_one() {
        let mut pacer = PacerState::new(100.0, 100.0, false);
        let now = Instant::now();
        pacer.pause_at(now, Duration::from_secs(5));
        pacer.pause_at(now, Duration::from_secs(2));

        let wait = pacer.reserve(now + Duration::from_millis(10));
        assert!(
            wait >= Duration::from_millis(4900),
            "новая короткая пауза не должна срезать длинную: {wait:?}"
        );
    }

    #[test]
    fn unlimited_pacer_ignores_pause() {
        let mut pacer = PacerState::new(1.0, 1.0, true);
        let now = Instant::now();
        pacer.pause_at(now, Duration::from_secs(30));

        assert!(
            pacer.reserve(now).is_zero(),
            "тестовый безлимитный пейсер не должен тормозить"
        );
    }

    #[test]
    fn retry_after_is_parsed_and_clamped() {
        assert_eq!(
            retry_after_delay(&headers_with_retry_after("29")),
            Some(Duration::from_secs(29))
        );
        assert_eq!(
            retry_after_delay(&headers_with_retry_after("0")),
            Some(Duration::from_secs(1)),
            "нулевая пауза поднимается до минимальной"
        );
        assert_eq!(
            retry_after_delay(&headers_with_retry_after("9999")),
            Some(Duration::from_secs(60)),
            "слишком длинная пауза ограничивается сверху"
        );
        assert_eq!(retry_after_delay(&headers_with_retry_after("abc")), None);
        assert_eq!(retry_after_delay(&HeaderMap::new()), None);
    }

    #[test]
    fn rate_limit_status_registers_pause() {
        let _guard = crate::test_support::lock_launcher_rate_limit_tests_blocking();
        super::clear_pause_for_tests();

        register_server_throttle(500, &headers_with_retry_after("30"));
        assert_eq!(
            super::paused_seconds_for_tests(),
            None,
            "не-429 ответ не должен вводить паузу"
        );

        register_server_throttle(429, &headers_with_retry_after("5"));
        assert_eq!(
            super::paused_seconds_for_tests(),
            Some(4),
            "429 с Retry-After обязан включить паузу"
        );

        super::clear_pause_for_tests();
    }

    #[test]
    fn pause_for_keeps_global_pause_registered() {
        let _guard = crate::test_support::lock_launcher_rate_limit_tests_blocking();
        super::clear_pause_for_tests();

        pause_for(Duration::from_millis(200));
        assert_eq!(
            super::paused_seconds_for_tests(),
            Some(0),
            "минимальная пауза всё равно регистрируется"
        );

        super::clear_pause_for_tests();
    }
}
