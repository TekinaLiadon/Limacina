use super::{StepChannel, StepEvent};
use crate::test_support::{step_event_id, LauncherDirGuard, TEST_LOCK_TIMEOUT};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static ENABLED: AtomicBool = AtomicBool::new(false);
static EVENTS: Mutex<Vec<(StepChannel, StepEvent)>> = Mutex::new(Vec::new());
static WINDOW: Mutex<()> = Mutex::new(());

pub(crate) fn lock_window(timeout: std::time::Duration) -> std::sync::MutexGuard<'static, ()> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match WINDOW.try_lock() {
            Ok(window) => return window,
            Err(std::sync::TryLockError::Poisoned(poisoned)) => return poisoned.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                if std::time::Instant::now() >= deadline {
                    panic!(
                            "Таймаут захвата WINDOW ({timeout:?}): возможна инверсия порядка блокировок CaptureGuard и LauncherDirGuard"
                        );
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
}

pub(crate) struct CaptureGuard {
    _window: std::sync::MutexGuard<'static, ()>,
}

impl CaptureGuard {
    pub(crate) fn new() -> Self {
        let _window = lock_window(TEST_LOCK_TIMEOUT);
        EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
        ENABLED.store(true, Ordering::SeqCst);
        Self { _window }
    }
}

impl Drop for CaptureGuard {
    fn drop(&mut self) {
        ENABLED.store(false, Ordering::SeqCst);
    }
}

pub(crate) fn record(channel: StepChannel, event: &StepEvent) {
    if !ENABLED.load(Ordering::SeqCst) {
        return;
    }
    EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((channel, event.clone()));
}

pub(crate) fn captured() -> Vec<(StepChannel, StepEvent)> {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub(crate) fn captured_terminals(id: &str, channel: Option<StepChannel>) -> Vec<StepEvent> {
    captured()
        .into_iter()
        .filter(|(event_channel, event)| {
            channel.is_none_or(|c| *event_channel == c) && step_event_id(event) == id
        })
        .filter(|(_, event)| matches!(event, StepEvent::Finished { .. } | StepEvent::Failed { .. }))
        .map(|(_, event)| event)
        .collect()
}

pub(crate) fn assert_launch_finished(id: &str) {
    let terminals = captured_terminals(id, Some(StepChannel::Launch));
    assert_eq!(
        terminals.len(),
        1,
        "шаг {id} должен завершиться ровно один раз: {terminals:?}"
    );
    assert!(
        matches!(terminals.first(), Some(StepEvent::Finished { .. })),
        "шаг {id} должен завершиться успехом: {terminals:?}"
    );
}

pub(crate) fn assert_launch_failed(id: &str) {
    let terminals = captured_terminals(id, Some(StepChannel::Launch));
    assert_eq!(
        terminals.len(),
        1,
        "шаг {id} должен завершиться ровно один раз: {terminals:?}"
    );
    assert!(
        matches!(terminals.first(), Some(StepEvent::Failed { .. })),
        "шаг {id} должен завершиться ошибкой: {terminals:?}"
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TerminalExpectation {
    Failed,
    Finished { skipped: bool },
}

pub(crate) fn assert_single_terminal(
    id: &str,
    channel: Option<StepChannel>,
    expected: TerminalExpectation,
) {
    let terminals = captured_terminals(id, channel);
    assert_eq!(
        terminals.len(),
        1,
        "для шага {id} ожидается ровно одно терминальное событие: {terminals:?}"
    );
    let matched = match (terminals.first(), expected) {
        (Some(StepEvent::Failed { .. }), TerminalExpectation::Failed) => true,
        (
            Some(StepEvent::Finished { skipped, .. }),
            TerminalExpectation::Finished {
                skipped: expected_skipped,
            },
        ) => *skipped == expected_skipped,
        _ => false,
    };
    assert!(
        matched,
        "терминальное событие шага {id} должно быть {expected:?}, получено: {terminals:?}"
    );
}

pub(crate) async fn seed_intact_project_file(
    label: &str,
) -> (LauncherDirGuard, CaptureGuard, PathBuf) {
    let dir = LauncherDirGuard::acquire(label).await;
    let capture = CaptureGuard::new();
    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("libraries")).expect("создание директории");
    std::fs::write(base.join("libraries/a.jar"), b"content").expect("целый файл");
    (dir, capture, base)
}
