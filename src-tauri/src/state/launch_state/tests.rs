use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use super::{
    cancellable, cancellable_with, is_launch_cancelled, launch_in_progress, request_launch_cancel,
    try_acquire_launch_step,
};
use crate::test_support::lock_launch_step_tests;
use crate::utils::errors::LauncherError;

#[cfg(test)]
fn reset_for_tests() {
    super::LAUNCH_STEP_OWNER.store(0, Ordering::SeqCst);
    super::store_launch_cancel(false);
}

#[test]
fn second_acquire_is_rejected_with_typed_error() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();

    let first = try_acquire_launch_step().expect("свободный шаг захватывается");
    assert!(launch_in_progress());

    let error =
        try_acquire_launch_step().expect_err("параллельный шаг должен отклоняться на бекенде");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::LaunchInProgress)
        ),
        "ожидается типизированная ошибка: {error}"
    );
    assert!(
        error.to_string().contains("уже выполняются"),
        "сообщение должно объяснять состояние: {error}"
    );

    drop(first);
    assert!(!launch_in_progress());
}

#[test]
fn concurrent_acquire_yields_single_winner() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("тестовый рантайм");
    let winners = Arc::new(AtomicU64::new(0));
    let attempts = 8;
    let results = runtime.block_on(async {
        let mut handles = Vec::new();
        for _ in 0..attempts {
            let winners = Arc::clone(&winners);
            handles.push(tokio::task::spawn_blocking(
                move || match try_acquire_launch_step() {
                    Ok(guard) => {
                        winners.fetch_add(1, Ordering::SeqCst);
                        Some(guard)
                    }
                    Err(_) => None,
                },
            ));
        }
        let mut guards = Vec::new();
        for handle in handles {
            guards.push(handle.await.expect("задача захвата"));
        }
        guards
    });

    assert_eq!(
        winners.load(Ordering::SeqCst),
        1,
        "ровно один из параллельных start/download/init должен пройти"
    );
    assert!(launch_in_progress());
    drop(results);
    assert!(!launch_in_progress());
}

#[test]
fn stale_guard_drop_keeps_current_owner() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();

    let stale = try_acquire_launch_step().expect("первый захват");
    reset_for_tests();
    let fresh = try_acquire_launch_step().expect("второй захват после сброса");
    drop(stale);
    assert!(
        launch_in_progress(),
        "дроп устаревшего гарда не должен сбрасывать текущий шаг"
    );

    drop(fresh);
    assert!(!launch_in_progress());
}

#[test]
fn cancel_flag_is_set_only_while_a_step_owns_the_launch() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();

    assert!(!request_launch_cancel());
    assert!(!is_launch_cancelled());

    let step = try_acquire_launch_step().expect("захват шага запуска");
    assert!(request_launch_cancel());
    assert!(is_launch_cancelled());

    drop(step);
    assert!(
        !is_launch_cancelled(),
        "после завершения шага флаг отмены должен сбрасываться"
    );
}

#[test]
fn stale_guard_drop_keeps_cancel_flag_of_current_owner() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();

    let stale = try_acquire_launch_step().expect("первый захват");
    reset_for_tests();
    let fresh = try_acquire_launch_step().expect("второй захват");
    assert!(request_launch_cancel());
    drop(stale);

    assert!(
        is_launch_cancelled(),
        "устаревший гард не должен сбрасывать отмену активного шага"
    );
    drop(fresh);
    assert!(!is_launch_cancelled());
}

#[test]
fn cancellable_returns_ready_output_and_passes_inner_error() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("тестовый рантайм");
    runtime.block_on(async {
        assert_eq!(cancellable(async { 7 }).await.expect("без отмены"), 7);
        let inner = cancellable(async { Err::<u8, &str>("сбой внутри") })
            .await
            .expect("внутренняя ошибка не должна подменяться отменой");
        assert_eq!(inner, Err("сбой внутри"));
    });
}

#[test]
fn cancellable_returns_cancelled_error_for_already_cancelled_and_pending_future() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();
    let step = try_acquire_launch_step().expect("захват шага запуска");
    assert!(request_launch_cancel());

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("тестовый рантайм");
    let pending_error = runtime
        .block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(2),
                cancellable(std::future::pending::<()>()),
            )
            .await
        })
        .expect("отмена должна прийти до таймаута теста")
        .expect_err("отмена должна прерывать ожидание");
    assert!(
        matches!(
            pending_error.downcast_ref::<LauncherError>(),
            Some(LauncherError::Cancelled)
        ),
        "ожидается Cancelled: {pending_error:#}"
    );
    assert!(
        pending_error.to_string().contains("Загрузка отменена"),
        "текст ошибки отмены должен сохраниться: {pending_error}"
    );
    let ready_error = runtime
        .block_on(cancellable(async { 1 }))
        .expect_err("готовое будущее не должно выполняться после отмены");
    assert!(matches!(
        ready_error.downcast_ref::<LauncherError>(),
        Some(LauncherError::Cancelled)
    ));
    drop(step);
}

#[test]
fn cancellable_aborts_pending_future_when_cancel_requested_later() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();
    let step = try_acquire_launch_step().expect("захват шага запуска");

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("тестовый рантайм");
    runtime.block_on(async {
        let waiting = tokio::time::timeout(
            std::time::Duration::from_millis(150),
            cancellable(std::future::pending::<()>()),
        )
        .await;
        assert!(
            waiting.is_err(),
            "без отмены ожидание не должно завершаться"
        );

        let cancel_later = async {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            assert!(request_launch_cancel());
        };
        let (result, ()) = tokio::join!(
            async {
                tokio::time::timeout(
                    std::time::Duration::from_secs(2),
                    cancellable(std::future::pending::<()>()),
                )
                .await
                .expect("отмена должна сработать до таймаута теста")
            },
            cancel_later
        );
        let error = result.expect_err("отмена во время ожидания должна вернуть ошибку");
        assert!(matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::Cancelled)
        ));
    });
    drop(step);
}

#[test]
fn cancellable_with_respects_local_cancel_flag() {
    let _guard = lock_launch_step_tests();
    reset_for_tests();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("тестовый рантайм");
    runtime.block_on(async {
        let flag = AtomicBool::new(false);
        assert_eq!(
            cancellable_with(async { 9 }, Some(&flag))
                .await
                .expect("флаг не выставлен"),
            9
        );
        flag.store(true, Ordering::Relaxed);
        let error = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            cancellable_with(std::future::pending::<()>(), Some(&flag)),
        )
        .await
        .expect("локальный флаг должен сработать до таймаута теста")
        .expect_err("локальный флаг должен прерывать ожидание");
        assert!(matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::Cancelled)
        ));
    });
}
