use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

struct MockClient {
    log: Arc<StdMutex<Vec<String>>>,
    fail_set_activity: Arc<AtomicBool>,
    hang_set_activity_once: Arc<AtomicBool>,
    hang_millis: Arc<AtomicU64>,
}

impl DiscordIpcTransport for MockClient {
    fn connect(&mut self) -> Result<(), String> {
        self.log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push("connect".to_string());
        Ok(())
    }

    fn set_activity(&mut self, presence: PresenceActivity) -> Result<(), String> {
        let entry = format!("set:{}|{}", presence.details, presence.state);
        if self.hang_set_activity_once.swap(false, Ordering::SeqCst) {
            let millis = self.hang_millis.load(Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(millis));
        }
        self.log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(entry);
        if self.fail_set_activity.load(Ordering::Relaxed) {
            Err("ipc pipe broken".to_string())
        } else {
            Ok(())
        }
    }

    fn close(&mut self) {
        self.log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push("close".to_string());
    }
}

static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct MockHandles {
    log: Arc<StdMutex<Vec<String>>>,
    fail_set: Arc<AtomicBool>,
    hang_once: Arc<AtomicBool>,
    hang_millis: Arc<AtomicU64>,
}

fn mock_factory() -> (ClientFactory, MockHandles) {
    let log = Arc::new(StdMutex::new(Vec::new()));
    let fail_set = Arc::new(AtomicBool::new(false));
    let hang_once = Arc::new(AtomicBool::new(false));
    let hang_millis = Arc::new(AtomicU64::new(0));
    let handles = MockHandles {
        log: Arc::clone(&log),
        fail_set: Arc::clone(&fail_set),
        hang_once: Arc::clone(&hang_once),
        hang_millis: Arc::clone(&hang_millis),
    };
    let factory: ClientFactory = Arc::new(move |_client_id| {
        Ok(Box::new(MockClient {
            log: Arc::clone(&log),
            fail_set_activity: Arc::clone(&fail_set),
            hang_set_activity_once: Arc::clone(&hang_once),
            hang_millis: Arc::clone(&hang_millis),
        }))
    });
    (factory, handles)
}

fn calls(log: &Arc<StdMutex<Vec<String>>>) -> Vec<String> {
    log.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

async fn reset(factory: Option<ClientFactory>) {
    env::set_var("DISCORD_CLIENT_ID", "test-client-id");
    override_client_factory_for_tests(factory);
    set_enabled(false).await;
    on_game_exit().await;
}

#[tokio::test]
async fn disabled_presence_records_game_and_restores_on_enable() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;

    set_game_activity("1.20.1", "Avelmor", None).await;
    assert!(
        calls(&handles.log).is_empty(),
        "выключенный presence не должен подключаться к IPC"
    );

    set_enabled(true).await;
    assert_eq!(
        calls(&handles.log),
        vec![
            "connect".to_string(),
            "set:Minecraft 1.20.1|Avelmor".to_string()
        ],
        "включение во время игры должно восстановить активность игры"
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn game_exit_returns_to_launcher_presence() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;

    set_enabled(true).await;
    set_game_activity("1.21.1", "Proj", None).await;
    on_game_exit().await;

    assert_eq!(
        calls(&handles.log),
        vec![
            "connect".to_string(),
            "set:В лаунчере|Limacina".to_string(),
            "set:Minecraft 1.21.1|Proj".to_string(),
            "set:В лаунчере|Limacina".to_string(),
        ]
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn missing_client_id_keeps_presence_disconnected() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;

    env::remove_var("DISCORD_CLIENT_ID");
    set_enabled(true).await;
    assert!(
        calls(&handles.log).is_empty(),
        "без client id подключение невозможно"
    );

    env::set_var("DISCORD_CLIENT_ID", "test-client-id");
    set_enabled(true).await;
    assert_eq!(
        calls(&handles.log),
        vec!["connect".to_string(), "set:В лаунчере|Limacina".to_string()]
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn set_activity_failure_disconnects_and_next_apply_reconnects() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;

    handles.fail_set.store(true, Ordering::Relaxed);
    set_enabled(true).await;
    assert_eq!(
        calls(&handles.log),
        vec![
            "connect".to_string(),
            "set:В лаунчере|Limacina".to_string(),
            "close".to_string()
        ],
        "сбой set_activity должен закрывать клиент"
    );

    handles.fail_set.store(false, Ordering::Relaxed);
    on_game_exit().await;
    assert_eq!(
        calls(&handles.log)[3..],
        ["connect".to_string(), "set:В лаунчере|Limacina".to_string()],
        "после сбоя следующий переход должен переподключиться"
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn exited_game_flag_skips_activity_recording() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;

    set_enabled(true).await;
    let exited = Arc::new(AtomicBool::new(true));
    set_game_activity("1.21.1", "Proj", Some(Arc::clone(&exited))).await;

    assert_eq!(
        calls(&handles.log),
        vec!["connect".to_string(), "set:В лаунчере|Limacina".to_string()],
        "завершённая игра не должна записывать активность"
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn settings_change_between_launch_and_game_window_wins_over_stale_flag() {
    let _guard = TEST_LOCK.lock().await;

    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;
    set_enabled(true).await;
    set_enabled(false).await;
    set_game_activity("1.21.1", "Proj", None).await;

    assert_eq!(
            calls(&handles.log),
            vec![
                "connect".to_string(),
                "set:В лаунчере|Limacina".to_string(),
                "close".to_string()
            ],
            "открытие окна игры не должно переподключать presence по устаревшему значению из контекста запуска"
        );

    override_client_factory_for_tests(None);

    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;
    set_enabled(false).await;
    set_enabled(true).await;
    set_game_activity("1.21.1", "Proj", None).await;

    assert_eq!(
        calls(&handles.log),
        vec![
            "connect".to_string(),
            "set:В лаунчере|Limacina".to_string(),
            "set:Minecraft 1.21.1|Proj".to_string()
        ],
        "включение presence во время загрузки игры должно пережить открытие окна"
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn slow_ipc_times_out_client_is_not_restored_and_next_apply_recovers() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;
    set_ipc_timeout_for_tests(Duration::from_millis(50));

    handles.hang_millis.store(250, Ordering::SeqCst);
    handles.hang_once.store(true, Ordering::SeqCst);
    set_enabled(true).await;

    assert!(
        discord_state()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .client
            .is_none(),
        "зависший IPC не должен возвращать клиент в состояние"
    );

    tokio::time::sleep(Duration::from_millis(350)).await;
    on_game_exit().await;

    assert_eq!(
        calls(&handles.log),
        vec![
            "connect".to_string(),
            "set:В лаунчере|Limacina".to_string(),
            "connect".to_string(),
            "set:В лаунчере|Limacina".to_string(),
        ],
        "после таймаута следующий переход должен создать новый клиент"
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn repeated_enable_reuses_single_connection() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;

    set_enabled(true).await;
    set_enabled(true).await;

    assert_eq!(
        calls(&handles.log),
        vec![
            "connect".to_string(),
            "set:В лаунчере|Limacina".to_string(),
            "set:В лаунчере|Limacina".to_string(),
        ],
        "повторное включение должно переиспользовать уже подключённый клиент"
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn disabling_without_connection_does_not_touch_ipc() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;

    set_enabled(false).await;

    assert!(
        calls(&handles.log).is_empty(),
        "выключение без активного клиента не должно трогать IPC"
    );

    override_client_factory_for_tests(None);
}

#[tokio::test]
async fn exited_flag_keeps_previous_game_activity() {
    let _guard = TEST_LOCK.lock().await;
    let (factory, handles) = mock_factory();
    reset(Some(factory)).await;
    set_enabled(true).await;
    set_game_activity("1.20.1", "Avelmor", None).await;

    let exited = Arc::new(AtomicBool::new(true));
    set_game_activity("1.21.1", "Other", Some(Arc::clone(&exited))).await;

    assert_eq!(
        calls(&handles.log),
        vec![
            "connect".to_string(),
            "set:В лаунчере|Limacina".to_string(),
            "set:Minecraft 1.20.1|Avelmor".to_string(),
        ],
        "активность завершённой игры не должна перезаписывать прежнюю"
    );

    override_client_factory_for_tests(None);
}
