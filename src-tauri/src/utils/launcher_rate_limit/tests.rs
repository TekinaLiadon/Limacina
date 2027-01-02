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
