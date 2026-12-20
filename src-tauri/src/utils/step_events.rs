use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::Emitter;

use crate::utils::logger_utils::global_app_handle;

const STEP_EVENT: &str = "launch-steps";
const INTEGRITY_EVENT: &str = "integrity-steps";
const JAVA_EVENT: &str = "java-download-steps";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepChannel {
    Launch,
    Integrity,
    Java,
}

impl StepChannel {
    fn event_name(&self) -> &'static str {
        match self {
            StepChannel::Launch => STEP_EVENT,
            StepChannel::Integrity => INTEGRITY_EVENT,
            StepChannel::Java => JAVA_EVENT,
        }
    }
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum StepEvent {
    Started {
        id: String,
        label: String,
    },
    Progress {
        id: String,
        current: u64,
        total: u64,
    },
    Detail {
        id: String,
        text: String,
    },
    Finished {
        id: String,
        skipped: bool,
    },
    Failed {
        id: String,
        message: String,
    },
}

fn emit_step_event(channel: StepChannel, event: &StepEvent) {
    #[cfg(test)]
    test_capture::record(channel, event);
    if let Some(app) = global_app_handle() {
        let _ = app.emit(channel.event_name(), event);
    }
}

#[cfg(test)]
pub(crate) mod test_capture {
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
            .filter(|(_, event)| {
                matches!(event, StepEvent::Finished { .. } | StepEvent::Failed { .. })
            })
            .map(|(_, event)| event)
            .collect()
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
}

#[derive(Clone)]
pub struct StepHandle {
    id: &'static str,
    state: Arc<StepState>,
    channel: StepChannel,
}

struct StepState {
    current: AtomicU64,
    total: AtomicU64,
    order: Mutex<()>,
}

impl StepHandle {
    pub fn start(id: &'static str, label: impl Into<String>) -> Self {
        Self::start_channel(StepChannel::Launch, id, label)
    }

    pub fn start_channel(channel: StepChannel, id: &'static str, label: impl Into<String>) -> Self {
        let handle = Self {
            id,
            state: Arc::new(StepState {
                current: AtomicU64::new(0),
                total: AtomicU64::new(0),
                order: Mutex::new(()),
            }),
            channel,
        };
        emit_step_event(
            channel,
            &StepEvent::Started {
                id: id.to_string(),
                label: label.into(),
            },
        );
        handle
    }

    pub fn detail(&self, text: &str) {
        emit_step_event(
            self.channel,
            &StepEvent::Detail {
                id: self.id.to_string(),
                text: text.to_string(),
            },
        );
    }

    pub fn set_total(&self, total: u64) {
        let _order = self.state.order.lock().unwrap_or_else(|e| e.into_inner());
        self.state.current.store(0, Ordering::Relaxed);
        self.state.total.store(total, Ordering::Relaxed);
        emit_step_event(
            self.channel,
            &StepEvent::Progress {
                id: self.id.to_string(),
                current: 0,
                total,
            },
        );
    }

    pub fn inc(&self) {
        let _order = self.state.order.lock().unwrap_or_else(|e| e.into_inner());
        let mut current = self.state.current.fetch_add(1, Ordering::Relaxed) + 1;
        let total = self.state.total.load(Ordering::Relaxed);
        if total > 0 {
            current = current.min(total);
        }
        emit_step_event(
            self.channel,
            &StepEvent::Progress {
                id: self.id.to_string(),
                current,
                total,
            },
        );
    }

    pub fn set_current(&self, current: u64) {
        let _order = self.state.order.lock().unwrap_or_else(|e| e.into_inner());
        let total = self.state.total.load(Ordering::Relaxed);
        let current = if total > 0 {
            current.min(total)
        } else {
            current
        };
        self.state.current.store(current, Ordering::Relaxed);
        emit_step_event(
            self.channel,
            &StepEvent::Progress {
                id: self.id.to_string(),
                current,
                total,
            },
        );
    }

    pub fn finish(self, skipped: bool) {
        emit_step_event(
            self.channel,
            &StepEvent::Finished {
                id: self.id.to_string(),
                skipped,
            },
        );
    }

    pub fn fail(self, message: impl Into<String>) {
        emit_step_event(
            self.channel,
            &StepEvent::Failed {
                id: self.id.to_string(),
                message: message.into(),
            },
        );
    }
}

#[macro_export]
macro_rules! step_try {
    ($step:expr, $expr:expr) => {
        match $expr {
            Ok(value) => value,
            Err(error) => {
                $step.fail(error.to_string());
                return Err(error.into());
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::{test_capture, StepChannel, StepEvent, StepHandle};

    fn progress_currents(id: &str) -> Vec<u64> {
        test_capture::captured()
            .into_iter()
            .filter(|(_, event)| match event {
                StepEvent::Progress { id: event_id, .. } => event_id == id,
                _ => false,
            })
            .filter_map(|(_, event)| match event {
                StepEvent::Progress { current, .. } => Some(current),
                _ => None,
            })
            .collect()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn parallel_incs_emit_progress_in_increment_order() {
        let _capture = test_capture::CaptureGuard::new();
        let step = StepHandle::start("test.progress", "Тест порядка");
        let total = 96u64;
        step.set_total(total);

        let mut tasks = Vec::new();
        for _ in 0..total {
            let step = step.clone();
            tasks.push(tokio::spawn(async move {
                step.inc();
            }));
        }
        for task in tasks {
            task.await.expect("задача инкремента");
        }

        assert_eq!(
            progress_currents("test.progress"),
            (0..=total).collect::<Vec<u64>>(),
            "эмит прогресса должен идти в порядке инкрементов без пропусков и повторов"
        );
    }

    #[test]
    fn inc_clamps_current_to_total() {
        let _capture = test_capture::CaptureGuard::new();
        let step = StepHandle::start("test.clamp", "Тест клэмпа");

        step.set_total(2);
        for _ in 0..5 {
            step.inc();
        }

        assert_eq!(
            progress_currents("test.clamp"),
            vec![0, 1, 2, 2, 2, 2],
            "прогресс не должен превышать total"
        );
    }

    #[test]
    fn set_total_resets_current_counter() {
        let _capture = test_capture::CaptureGuard::new();
        let step = StepHandle::start("test.reset", "Тест сброса");

        step.set_total(3);
        step.inc();
        step.inc();
        step.set_total(5);

        assert_eq!(
            progress_currents("test.reset"),
            vec![0, 1, 2, 0],
            "set_total должен сбрасывать счётчик текущего прогресса"
        );
    }

    #[test]
    fn java_channel_maps_to_java_download_steps_event() {
        assert_eq!(StepChannel::Java.event_name(), "java-download-steps");
    }

    #[test]
    fn set_current_emits_byte_progress_and_clamps_to_total() {
        let _capture = test_capture::CaptureGuard::new();
        let step = StepHandle::start_channel(StepChannel::Java, "test.bytes", "Тест байтов");
        step.set_total(100);
        step.set_current(40);
        step.set_current(150);

        let events: Vec<(u64, u64)> = test_capture::captured()
            .into_iter()
            .filter(|(channel, event)| {
                *channel == StepChannel::Java
                    && matches!(event, StepEvent::Progress { id, .. } if id == "test.bytes")
            })
            .filter_map(|(_, event)| match event {
                StepEvent::Progress { current, total, .. } => Some((current, total)),
                _ => None,
            })
            .collect();

        assert_eq!(
            events,
            vec![(0, 100), (40, 100), (100, 100)],
            "set_current должен эмитить байтовый прогресс и клэмпиться к total"
        );
    }

    #[test]
    fn set_current_without_total_keeps_downloaded_bytes() {
        let _capture = test_capture::CaptureGuard::new();
        let step = StepHandle::start_channel(StepChannel::Java, "test.no_total", "Тест без total");

        step.set_current(512);

        let events: Vec<(u64, u64)> = test_capture::captured()
            .into_iter()
            .filter(|(channel, event)| {
                *channel == StepChannel::Java
                    && matches!(event, StepEvent::Progress { id, .. } if id == "test.no_total")
            })
            .filter_map(|(_, event)| match event {
                StepEvent::Progress { current, total, .. } => Some((current, total)),
                _ => None,
            })
            .collect();

        assert_eq!(
            events,
            vec![(512, 0)],
            "без total скачанные байты не должны клэмпиться в ноль"
        );
    }

    #[test]
    fn capture_guard_times_out_instead_of_hanging() {
        use super::test_capture;
        use std::any::Any;
        use std::sync::mpsc;
        use std::thread;
        use std::time::{Duration, Instant};

        fn panic_payload_text(payload: Box<dyn Any + Send>) -> String {
            if let Some(message) = payload.downcast_ref::<String>() {
                return message.clone();
            }
            if let Some(message) = payload.downcast_ref::<&str>() {
                return (*message).to_string();
            }
            String::new()
        }

        let (acquired_tx, acquired_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let holder = thread::spawn(move || {
            let _capture = test_capture::CaptureGuard::new();
            acquired_tx
                .send(())
                .expect("сигнал о захвате WINDOW в отдельном потоке");
            let _ = release_rx.recv();
        });
        acquired_rx
            .recv()
            .expect("WINDOW должен быть захвачен в отдельном потоке");

        let (done_tx, done_rx) = mpsc::channel();
        let started = Instant::now();
        let caller = thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _guard = test_capture::lock_window(Duration::from_millis(50));
            }));
            let _ = done_tx.send(result.map_err(panic_payload_text));
        });
        let outcome = done_rx.recv_timeout(Duration::from_secs(1));
        let elapsed = started.elapsed();

        let _ = release_tx.send(());
        holder.join().expect("поток захвата WINDOW");
        let _ = caller.join();

        let payload =
            outcome.expect("захват WINDOW должен завершаться паникой меньше чем за секунду");
        let message = payload
            .expect_err("захват WINDOW при занятом локе должен паниковать по таймауту")
            .to_lowercase();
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
}
