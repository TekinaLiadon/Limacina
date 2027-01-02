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
fn emit_progress_emits_given_values_without_touching_counter() {
    let _capture = test_capture::CaptureGuard::new();
    let step = StepHandle::start("test.emit", "Тест эмита");
    step.set_total(10);

    step.emit_progress(0, 0);
    step.emit_progress(42, 7);
    step.inc();

    let events: Vec<(u64, u64)> = test_capture::captured()
        .into_iter()
        .filter(|(_, event)| matches!(event, StepEvent::Progress { id, .. } if id == "test.emit"))
        .filter_map(|(_, event)| match event {
            StepEvent::Progress { current, total, .. } => Some((current, total)),
            _ => None,
        })
        .collect();

    assert_eq!(
        events,
        vec![(0, 10), (0, 0), (42, 7), (1, 10)],
        "emit_progress передаёт значения как есть и не меняет счётчик"
    );
}

#[test]
fn capture_guard_times_out_instead_of_hanging() {
    use super::test_capture;
    use crate::test_support::panic_payload_text;
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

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

    let payload = outcome.expect("захват WINDOW должен завершаться паникой меньше чем за секунду");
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
