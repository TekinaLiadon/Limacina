use super::{
    lock_launcher_dir, panic_payload_text, ConfigFileGuard, LauncherDirGuard, LAUNCHER_DIR_LOCK,
};
use crate::state::launcher_config::LauncherConfig;
use std::time::{Duration, Instant};

#[tokio::test]
async fn config_file_guard_restores_previous_path() {
    let dir = LauncherDirGuard::acquire("config_guard_restore").await;
    let _outer = ConfigFileGuard::acquire(dir.root(), "outer.json");
    {
        let inner = ConfigFileGuard::acquire(dir.root(), "inner.json");
        LauncherConfig::default()
            .save()
            .expect("запись по внутреннему пути");
        assert!(dir.root().join("inner.json").exists());
        drop(inner);
    }
    LauncherConfig::default()
        .save()
        .expect("запись по внешнему пути");
    assert!(dir.root().join("outer.json").exists());
}

#[tokio::test]
async fn config_path_without_guard_is_rejected() {
    let _dir = LauncherDirGuard::acquire("config_guard_required").await;
    let error = LauncherConfig::load().expect_err("без ConfigFileGuard путь запрещён");
    assert!(
        error.to_string().contains("ConfigFileGuard"),
        "ошибка должна называть ConfigFileGuard: {error}"
    );
}

#[tokio::test]
async fn launcher_dir_acquire_times_out_instead_of_hanging() {
    let _held = LAUNCHER_DIR_LOCK.lock().await;
    let started = Instant::now();
    let task = tokio::spawn(lock_launcher_dir(Duration::from_millis(50)));
    let outcome = tokio::time::timeout(Duration::from_secs(1), task).await;
    let elapsed = started.elapsed();
    drop(_held);

    let joined =
        outcome.expect("захват LAUNCHER_DIR_LOCK должен завершаться меньше чем за секунду");
    let error = joined
        .expect_err("захват LAUNCHER_DIR_LOCK при занятом локе должен паниковать по таймауту");
    assert!(
        error.is_panic(),
        "ожидалась паника по таймауту, получено: {error}"
    );
    let message = panic_payload_text(error.into_panic()).to_lowercase();
    assert!(
        message.contains("таймаут"),
        "сообщение должно упоминать таймаут: {message}"
    );
    assert!(
        message.contains("инверси"),
        "сообщение должно упоминать возможную инверсию блокировок: {message}"
    );
    assert!(
        message.contains("блокиров"),
        "сообщение должно упоминать блокировки: {message}"
    );
    assert!(
        elapsed < Duration::from_secs(1),
        "захват должен ограниченно ждать и завершаться быстро, прошло {elapsed:?}"
    );
}
