use super::*;
use crate::test_support::lock_bandwidth_tests;
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

async fn lock_with_limit(kbps: Option<u64>) -> tokio::sync::MutexGuard<'static, ()> {
    let guard = lock_bandwidth_tests().await;
    set_limit(kbps);
    guard
}

async fn assert_throttled_1024kb() {
    let start = Instant::now();
    acquire(1024 * BYTES_PER_KB).await;
    assert!(start.elapsed() >= Duration::from_millis(100));
    set_limit(None);
}

#[tokio::test]
async fn unlimited_acquire_is_instant() {
    let _guard = lock_with_limit(None).await;

    let start = Instant::now();
    acquire(100_000_000).await;
    assert!(start.elapsed() < Duration::from_secs(1));

    set_limit(None);
}

#[tokio::test]
async fn acquire_blocks_after_bucket_drained() {
    let _guard = lock_with_limit(Some(8192)).await;

    acquire(8192 * BYTES_PER_KB).await;

    assert_throttled_1024kb().await;
}

#[tokio::test]
async fn oversized_acquire_waits_proportionally() {
    let _guard = lock_with_limit(Some(32)).await;

    let start = Instant::now();
    tokio::time::timeout(Duration::from_secs(10), acquire(64 * BYTES_PER_KB))
        .await
        .expect("acquire превысил таймаут");
    assert!(start.elapsed() >= Duration::from_millis(900));

    set_limit(None);
}

#[tokio::test]
async fn oversized_sequence_throttles_to_rate() {
    let _guard = lock_with_limit(Some(64)).await;

    let start = Instant::now();
    tokio::time::timeout(Duration::from_secs(15), async {
        acquire(64 * BYTES_PER_KB).await;
        acquire(128 * BYTES_PER_KB).await;
        acquire(128 * BYTES_PER_KB).await;
    })
    .await
    .expect("acquire превысил таймаут");
    assert!(start.elapsed() >= Duration::from_millis(3900));

    set_limit(None);
}

#[tokio::test]
async fn oversized_acquire_drains_bucket_for_next_acquire() {
    let _guard = lock_with_limit(Some(8192)).await;

    tokio::time::timeout(Duration::from_secs(5), acquire(16_384 * BYTES_PER_KB))
        .await
        .expect("acquire превысил таймаут");

    assert_throttled_1024kb().await;
}

#[tokio::test]
async fn zero_limit_disables_throttling() {
    let _guard = lock_with_limit(Some(1024)).await;
    set_limit(Some(0));

    let start = Instant::now();
    acquire(50_000_000).await;
    assert!(start.elapsed() < Duration::from_secs(1));

    set_limit(None);
}

#[test]
fn prop_bandwidth_limit_boundaries_do_not_panic() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let _guard = runtime.block_on(lock_bandwidth_tests());
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    });
    let strategy = prop_oneof![Just(0u64), Just(1u64), Just(u64::MAX), any::<u64>(),];
    runner
        .run(&strategy, |kbps| {
            set_limit(None);
            set_limit(Some(kbps));
            futures::executor::block_on(acquire(0));
            futures::executor::block_on(acquire(1));
            set_limit(None);
            Ok(())
        })
        .expect("property bandwidth limit boundaries");
}

#[test]
fn prop_wait_secs_boundaries() {
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    });
    let strategy = (1u64..=u64::MAX, 0u64..=u64::MAX, 0u64..=1024);
    runner
        .run(&strategy, |(rate, debt, extra)| {
            prop_assert_eq!(wait_secs_for(rate, 0.0), 0.0);
            prop_assert_eq!(wait_secs_for(rate, debt as f64), 0.0);
            let tokens = -(debt as f64);
            let wait = wait_secs_for(rate, tokens);
            if debt == 0 {
                prop_assert_eq!(wait, 0.0);
            } else {
                let raw = debt as f64 / rate as f64;
                let expected = raw.max(0.001);
                prop_assert!(wait >= 0.001, "ожидание меньше 1 мс");
                prop_assert!(wait >= raw, "ожидание меньше долга/скорость");
                prop_assert!(
                    wait <= expected * (1.0 + 1e-12) + 1e-15,
                    "ожидание {} превышает ожидаемое {}",
                    wait,
                    expected
                );
                let wait_more = wait_secs_for(rate, -(debt.saturating_add(extra) as f64));
                prop_assert!(
                    wait_more >= wait,
                    "больший долг {} уменьшил ожидание с {} до {}",
                    extra,
                    wait,
                    wait_more
                );
            }
            Ok(())
        })
        .expect("property bandwidth wait boundaries");
}
