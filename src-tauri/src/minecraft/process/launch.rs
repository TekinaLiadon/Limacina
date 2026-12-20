use anyhow::Result;
use serde::Serialize;
use std::collections::VecDeque;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use std::{
    process::{Command, Stdio},
    thread,
};
use tauri::{AppHandle, Emitter};

use crate::utils::errors::LauncherError;
use crate::utils::get_classpath_separator;
use crate::{log_err, log_info, minecraft::structs::GameConfig};

use super::game_running;
use super::jvm_args::{active_processor_count_flag, cds_archive_path, finalize_jvm_args};
#[cfg(target_os = "windows")]
use super::output::has_visible_game_window;
use super::output::{exit_reason, panic_payload_text, spawn_output_reader, ERROR_TAIL_LINES};
use super::session::{
    kill_and_reap, mark_game_finalized, register_game_session, remove_game_session, SharedGameChild,
};

#[cfg(target_os = "windows")]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameExitPayload {
    pub success: bool,
    pub code: Option<i32>,
    pub reason: Option<String>,
    pub username: String,
    pub killed_by_launcher: bool,
}

pub struct GameProcess {
    window_opened: Arc<AtomicBool>,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    game_pid: u32,
    exited: Arc<AtomicBool>,
    exit_status: Arc<StdMutex<Option<String>>>,
    last_output: Arc<StdMutex<VecDeque<String>>>,
}

impl GameProcess {
    pub(super) fn new(game_pid: u32) -> Self {
        Self {
            window_opened: Arc::new(AtomicBool::new(false)),
            game_pid,
            exited: Arc::new(AtomicBool::new(false)),
            exit_status: Arc::new(StdMutex::new(None)),
            last_output: Arc::new(StdMutex::new(VecDeque::new())),
        }
    }

    pub fn exited_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.exited)
    }

    pub async fn wait_for_window(&self, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        loop {
            if self.detect_window() {
                self.window_opened.store(true, AtomicOrdering::Relaxed);
                log_info!("Окно игры открыто");
                return Ok(());
            }
            if self.exited.load(AtomicOrdering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(300)).await;
                let status = self
                    .exit_status
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone()
                    .unwrap_or_else(|| "неизвестный статус".to_string());
                let tail = self.output_tail();
                let details = if tail.is_empty() {
                    String::new()
                } else {
                    format!("\n{}", tail)
                };
                return Err(LauncherError::GameProcess(format!(
                    "Игра завершилась до открытия окна ({status}){details}"
                ))
                .into());
            }
            if crate::state::launch_state::is_launch_cancelled() {
                log_info!("Ожидание окна игры прервано отменой запуска");
                return Ok(());
            }
            if Instant::now() >= deadline {
                log_info!(
                    "Окно игры не обнаружено за {} сек, ожидание прекращено",
                    timeout.as_secs()
                );
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }

    fn detect_window(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            has_visible_game_window(self.game_pid)
        }
        #[cfg(not(target_os = "windows"))]
        {
            self.window_opened.load(AtomicOrdering::Relaxed)
        }
    }

    fn output_tail(&self) -> String {
        let log = self.last_output.lock().unwrap_or_else(|e| e.into_inner());
        let len = log.len();
        log.iter()
            .skip(len.saturating_sub(ERROR_TAIL_LINES))
            .cloned()
            .collect::<Vec<String>>()
            .join("\n")
    }

    pub fn has_exited(&self) -> bool {
        self.exited.load(AtomicOrdering::Relaxed)
    }

    pub fn window_opened(&self) -> bool {
        self.window_opened.load(AtomicOrdering::Relaxed)
    }
}

pub fn find_authlib_jar(game_dir: &Path) -> Option<PathBuf> {
    let jar = game_dir.join("authlib-injector.jar");
    if jar.exists() {
        log_info!("Найден authlib-injector: authlib-injector.jar");
        Some(jar)
    } else {
        None
    }
}

pub fn spawn_game_process(
    app: AppHandle,
    config: GameConfig,
    server_url: Option<&str>,
    username: String,
    project: String,
    java_major: Option<u32>,
    cpu_cores: Option<u16>,
) -> Result<GameProcess> {
    log_info!("\nЗапуск Minecraft...");
    log_info!("Main class: {}", &config.main_class);
    log_info!("Java: {:?}", &config.java_path);
    log_info!("Classpath entries: {}", config.classpath.len());

    if !config.java_path.exists() {
        log_err!("Java не найдена: {:?}", config.java_path);
        return Err(
            LauncherError::Java(format!("Файл Java не найден: {:?}", config.java_path)).into(),
        );
    }

    let mut command = Command::new(&config.java_path);
    let separator = get_classpath_separator();
    let classpath = &config.classpath.join(separator);
    let jvm_args: Vec<String> = config
        .jvm_args
        .iter()
        .filter(|&arg| !arg.is_empty())
        .cloned()
        .collect();

    let authlib_agent = match (server_url, super::find_authlib_jar(&config.game_dir)) {
        (Some(server_url), Some(authlib_path)) => {
            let agent_arg = format!(
                "-javaagent:{}={}",
                authlib_path.to_string_lossy(),
                server_url
            );
            log_info!("Authlib-injector: {}", agent_arg);
            Some(agent_arg)
        }
        _ => None,
    };
    let jvm_args = finalize_jvm_args(
        jvm_args,
        authlib_agent,
        !cfg!(debug_assertions),
        cds_archive_path(java_major, &config.game_dir, &config.classpath, &username).as_deref(),
        active_processor_count_flag(cpu_cores, java_major),
    )?;

    let classpath_preview = config
        .classpath
        .iter()
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .join(separator);
    log_info!(
        "Classpath: {} записей, первые: {classpath_preview}",
        config.classpath.len()
    );
    log_info!("{}", jvm_args.join(" "));
    command
        .args(jvm_args)
        .arg("-cp")
        .arg(classpath)
        .arg(&config.main_class)
        .args(config.game_args)
        .current_dir(&config.game_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = command.spawn().map_err(|e| {
        LauncherError::GameProcess(format!("Не удалось запустить Java процесс: {e:#}"))
    })?;
    let Some(stdout) = child.stdout.take() else {
        kill_and_reap(&mut child);
        return Err(
            LauncherError::GameProcess("Не удалось получить stdout процесса".to_string()).into(),
        );
    };
    let Some(stderr) = child.stderr.take() else {
        kill_and_reap(&mut child);
        return Err(
            LauncherError::GameProcess("Не удалось получить stderr процесса".to_string()).into(),
        );
    };
    let game_pid = child.id();
    let (shared_child, launcher_terminated) =
        match register_game_session(child, &username, &project) {
            Ok(session) => session,
            Err(mut orphan) => {
                kill_and_reap(&mut orphan);
                return Err(LauncherError::GameProcess(format!(
                    "Игра уже запущена с аккаунта {username}, повторный запуск невозможен"
                ))
                .into());
            }
        };

    let process = GameProcess::new(game_pid);

    let stdout_reader = spawn_output_reader(
        stdout,
        Arc::clone(&process.last_output),
        Arc::clone(&process.window_opened),
        false,
        username.clone(),
    );

    let stderr_reader = spawn_output_reader(
        stderr,
        Arc::clone(&process.last_output),
        Arc::clone(&process.window_opened),
        true,
        username.clone(),
    );

    let exited = Arc::clone(&process.exited);
    let exit_status = Arc::clone(&process.exit_status);
    let last_output = Arc::clone(&process.last_output);
    let exit_username = username.clone();
    thread::spawn(move || {
        let mut panic_guard = GameExitPanicGuard {
            app: app.clone(),
            exited: Arc::clone(&exited),
            child: Arc::clone(&shared_child),
            username: exit_username.clone(),
            armed: true,
        };
        let status = loop {
            let outcome = {
                let mut child = shared_child.lock().unwrap_or_else(|e| e.into_inner());
                child.try_wait()
            };
            match outcome {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => {}
                Err(e) => break Err(e),
            }
            thread::sleep(Duration::from_millis(100));
        };
        finish_game_exit(
            status,
            &last_output,
            &exited,
            &exit_status,
            &shared_child,
            &launcher_terminated,
            &exit_username,
            |payload| {
                if let Err(e) = app.emit("game-exit", payload) {
                    log_err!(
                        "Не удалось отправить событие game-exit ({}): {}",
                        exit_username,
                        e
                    );
                }
                after_game_exit(&app, &exit_username);
            },
        );
        panic_guard.disarm();
        thread::spawn(move || {
            if let Err(payload) = stdout_reader.join() {
                log_err!(
                    "Поток чтения stdout игры ({}) прерван: {}",
                    exit_username,
                    panic_payload_text(payload.as_ref())
                );
            }
            if let Err(payload) = stderr_reader.join() {
                log_err!(
                    "Поток чтения stderr игры ({}) прерван: {}",
                    exit_username,
                    panic_payload_text(payload.as_ref())
                );
            }
        });
    });

    Ok(process)
}

fn after_game_exit(app: &AppHandle, username: &str) {
    crate::tray::remove_game_session(app, username);
    if !game_running() {
        tauri::async_runtime::spawn(crate::discord::on_game_exit());
    }
}

#[allow(clippy::too_many_arguments)]
fn finish_game_exit<F: FnOnce(super::GameExitPayload)>(
    status: std::io::Result<std::process::ExitStatus>,
    last_output: &StdMutex<VecDeque<String>>,
    exited: &AtomicBool,
    exit_status: &StdMutex<Option<String>>,
    shared_child: &SharedGameChild,
    launcher_terminated: &AtomicBool,
    username: &str,
    on_exit: F,
) {
    let (result, payload) = match status {
        Ok(status) => {
            log_info!("Minecraft завершился ({}): {:?}", username, status);
            let reason = if status.success() {
                None
            } else {
                exit_reason(last_output)
            };
            let payload = GameExitPayload {
                success: status.success(),
                code: status.code(),
                reason,
                username: username.to_string(),
                killed_by_launcher: launcher_terminated.load(AtomicOrdering::Relaxed),
            };
            (Some(status.to_string()), payload)
        }
        Err(e) => {
            log_err!("Ошибка ожидания процесса: {}", e);
            (
                Some(format!("ошибка ожидания: {}", e)),
                GameExitPayload {
                    success: false,
                    code: None,
                    reason: None,
                    username: username.to_string(),
                    killed_by_launcher: launcher_terminated.load(AtomicOrdering::Relaxed),
                },
            )
        }
    };
    *exit_status.lock().unwrap_or_else(|e| e.into_inner()) = result;
    exited.store(true, AtomicOrdering::Relaxed);
    remove_game_session(shared_child);
    on_exit(payload);
}

struct GameExitPanicGuard {
    app: AppHandle,
    exited: Arc<AtomicBool>,
    child: SharedGameChild,
    username: String,
    armed: bool,
}

impl GameExitPanicGuard {
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for GameExitPanicGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        log_err!("Поток ожидания игры прерван, принудительная очистка состояния игры");
        mark_game_finalized(&self.exited, &self.child);
        if let Err(e) = self.app.emit(
            "game-exit",
            GameExitPayload {
                success: false,
                code: None,
                reason: None,
                username: self.username.clone(),
                killed_by_launcher: false,
            },
        ) {
            log_err!(
                "Не удалось отправить game-exit после сбоя потока ожидания ({}): {}",
                self.username,
                e
            );
        }
        after_game_exit(&self.app, &self.username);
    }
}

#[cfg(test)]
mod process_helpers_tests {
    use super::{finalize_jvm_args, find_authlib_jar, GameProcess};
    #[cfg(not(target_os = "windows"))]
    use crate::minecraft::process::output::is_window_open_marker;
    use crate::minecraft::process::output::{
        exit_reason, spawn_output_reader, track_output, OUTPUT_TAIL_LIMIT, OUT_OF_MEMORY_MARKER,
    };
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
    use std::sync::{Arc, Mutex as StdMutex};
    use std::time::Duration;

    fn process_with_output(lines: &[&str]) -> GameProcess {
        GameProcess {
            last_output: Arc::new(StdMutex::new(
                lines
                    .iter()
                    .map(|line| line.to_string())
                    .collect::<VecDeque<String>>(),
            )),
            ..GameProcess::new(0)
        }
    }

    #[test]
    fn finalize_jvm_args_puts_agent_first_and_attach_flag_last() {
        let args = finalize_jvm_args(
            vec!["-Xmx1G".to_string()],
            Some("-javaagent:authlib-injector.jar=https://server".to_string()),
            false,
            None,
            None,
        )
        .expect("валидные аргументы");
        assert_eq!(
            args,
            vec![
                "-javaagent:authlib-injector.jar=https://server".to_string(),
                "-Xmx1G".to_string()
            ]
        );

        let args = finalize_jvm_args(vec!["-Xmx1G".to_string()], None, true, None, None)
            .expect("валидные аргументы");
        assert_eq!(
            args,
            vec![
                "-Xmx1G".to_string(),
                "-XX:+DisableAttachMechanism".to_string()
            ],
            "disable-attach добавляется последним"
        );
    }

    #[test]
    fn finalize_jvm_args_rejects_forbidden_user_agent() {
        let error = finalize_jvm_args(
            vec!["-Xmx1G".to_string(), "-javaagent:evil.jar".to_string()],
            None,
            true,
            None,
            None,
        )
        .expect_err("пользовательский агент должен отклоняться");
        assert!(
            error.to_string().contains("-javaagent:evil.jar"),
            "ошибка должна называть аргумент: {error}"
        );
    }

    #[test]
    fn exit_reason_detects_out_of_memory_only() {
        let process = process_with_output(&[
            "Starting game",
            "java.lang.OutOfMemoryError: Java heap space",
        ]);
        let reason = exit_reason(&process.last_output);
        assert!(reason.is_some_and(|text| text.contains(OUT_OF_MEMORY_MARKER)));

        let clean = process_with_output(&["Starting game", "Sound engine started"]);
        assert!(exit_reason(&clean.last_output).is_none());
    }

    #[test]
    fn track_output_keeps_tail_limit_and_truncates_long_lines() {
        let log = Arc::new(StdMutex::new(VecDeque::new()));
        for i in 0..25 {
            track_output(&log, &format!("line {i}"));
        }
        track_output(&log, &"x".repeat(400));

        let log = log.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(log.len(), OUTPUT_TAIL_LIMIT, "буфер ограничен хвостом");
        assert_eq!(
            log.front().map(String::as_str),
            Some("line 6"),
            "самые старые строки вытесняются"
        );
        assert_eq!(
            log.back().map(String::as_str),
            Some("x".repeat(300).as_str()),
            "длинные строки обрезаются до 300 символов"
        );
    }

    #[test]
    fn output_tail_returns_last_five_lines() {
        let process = process_with_output(&["1", "2", "3", "4", "5", "6", "7"]);

        let tail = process.output_tail();

        assert_eq!(tail, "3\n4\n5\n6\n7");
    }

    #[test]
    fn window_markers_and_flags_reflect_game_state() {
        #[cfg(not(target_os = "windows"))]
        {
            assert!(is_window_open_marker("LWJGL Version: 3.3.1"));
            assert!(is_window_open_marker("Sound engine started"));
            assert!(!is_window_open_marker("Random game log line"));
        }

        let process = process_with_output(&[]);
        assert!(!process.has_exited());
        assert!(!process.window_opened());
    }

    #[tokio::test]
    async fn wait_for_window_errs_when_game_dies_before_window() {
        let dead = process_with_output(&["last log line before crash"]);
        dead.exited.store(true, AtomicOrdering::Relaxed);
        *dead.exit_status.lock().unwrap_or_else(|e| e.into_inner()) =
            Some("exit code 1".to_string());

        let error = dead
            .wait_for_window(Duration::from_secs(2))
            .await
            .expect_err("выход до окна должен дать ошибку");
        let text = error.to_string();
        assert!(
            text.contains("Игра завершилась до открытия окна (exit code 1)"),
            "ошибка должна содержать статус: {text}"
        );
        assert!(
            text.contains("last log line before crash"),
            "ошибка должна содержать хвост лога: {text}"
        );
    }

    #[cfg(not(target_os = "windows"))]
    #[tokio::test]
    async fn wait_for_window_ok_when_marker_flag_fires() {
        let opened = process_with_output(&[]);
        opened.window_opened.store(true, AtomicOrdering::Relaxed);
        opened
            .wait_for_window(Duration::from_millis(100))
            .await
            .expect("открытое окно — успех");
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn output_reader_tracks_lines_and_detects_window() {
        use std::io::Cursor;

        let last_output = Arc::new(StdMutex::new(VecDeque::new()));
        let window_opened = Arc::new(AtomicBool::new(false));

        let handle = spawn_output_reader(
            Cursor::new(b"LWJGL Version: 3.3\nplain line\n\xff\xfe binary\n".to_vec()),
            Arc::clone(&last_output),
            Arc::clone(&window_opened),
            false,
            "Steve".to_string(),
        );
        handle.join().expect("ридер не должен паниковать");

        assert!(
            window_opened.load(AtomicOrdering::Relaxed),
            "маркер окна открывает флаг"
        );
        let log = last_output.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            log.len(),
            3,
            "все строки, включая не-UTF-8 (lossy), попадают в буфер"
        );
    }

    #[tokio::test]
    async fn find_authlib_jar_detects_fixed_name() {
        let guard = crate::test_support::TempDir::new("authlib_jar");

        assert!(find_authlib_jar(&guard.0).is_none(), "без jar — None");

        std::fs::write(guard.0.join("authlib-injector.jar"), b"jar").unwrap();
        assert_eq!(
            find_authlib_jar(&guard.0),
            Some(guard.0.join("authlib-injector.jar"))
        );
    }
}

#[cfg(test)]
mod game_exit_tests {
    use super::{finish_game_exit, GameProcess};
    #[cfg(unix)]
    use crate::minecraft::process::output::spawn_output_reader;
    use crate::minecraft::process::session::{register_game_session, GAME_SESSIONS};
    use crate::minecraft::process::{ensure_session_free, game_running, lock_game_registry_tests};
    use std::collections::VecDeque;
    use std::process::{Command, Stdio};
    #[cfg(unix)]
    use std::sync::atomic::AtomicBool;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[cfg(unix)]
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex as StdMutex};
    #[cfg(unix)]
    use std::thread;
    #[cfg(unix)]
    use std::time::{Duration, Instant};

    struct RegistryCleanup;

    impl Drop for RegistryCleanup {
        fn drop(&mut self) {
            GAME_SESSIONS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
        }
    }

    #[cfg(unix)]
    struct BackgroundKiller {
        pid: Option<u32>,
    }

    #[cfg(unix)]
    impl BackgroundKiller {
        fn kill_now(&mut self) {
            if let Some(pid) = self.pid.take() {
                let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
            }
        }
    }

    #[cfg(unix)]
    impl Drop for BackgroundKiller {
        fn drop(&mut self) {
            self.kill_now();
        }
    }

    #[cfg(unix)]
    #[test]
    fn exit_notifies_without_waiting_for_inherited_pipe() {
        let _guard = lock_game_registry_tests();
        let _cleanup = RegistryCleanup;
        GAME_SESSIONS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();

        let dir = crate::test_support::TempDir::new("exit_inherited_pipe");
        let pid_file = dir.0.join("sleep.pid");
        let mut child = Command::new("sh")
            .args(["-c", "sleep 60 & echo $! > \"$1\"", "sh"])
            .arg(&pid_file)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("запуск sh-заглушки с фоновым sleep");
        let stdout = child.stdout.take().expect("stdout sh-заглушки");
        let stderr = child.stderr.take().expect("stderr sh-заглушки");
        let username = "PipePlayer";
        let (shared, launcher_terminated) =
            register_game_session(child, username, "PipeProj").expect("регистрация сессии");
        let process = GameProcess::new(0);
        let exited_flag = process.exited_flag();
        let last_output = Arc::new(StdMutex::new(VecDeque::new()));
        let window_opened = Arc::new(AtomicBool::new(false));
        let stdout_reader = spawn_output_reader(
            stdout,
            Arc::clone(&last_output),
            Arc::clone(&window_opened),
            false,
            username.to_string(),
        );
        let stderr_reader = spawn_output_reader(
            stderr,
            Arc::clone(&last_output),
            Arc::clone(&window_opened),
            true,
            username.to_string(),
        );
        let status: std::io::Result<std::process::ExitStatus> = loop {
            let outcome = {
                let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                guard.try_wait()
            };
            match outcome {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => thread::sleep(Duration::from_millis(20)),
                Err(e) => break Err(e),
            }
        };
        let pid_text = std::fs::read_to_string(&pid_file).expect("pid фонового sleep записан");
        let pid = pid_text
            .trim()
            .parse::<u32>()
            .expect("pid фонового sleep — число");
        let mut killer = BackgroundKiller { pid: Some(pid) };

        let exited = Arc::clone(&exited_flag);
        let exit_status = Arc::new(StdMutex::new(None));
        let (tx, rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let started = Instant::now();
        let finish = thread::spawn(move || {
            finish_game_exit(
                status,
                &last_output,
                &exited,
                &exit_status,
                &shared,
                &launcher_terminated,
                username,
                move |payload| {
                    let _ = tx.send(payload);
                },
            );
            let _ = done_tx.send(());
        });
        let payload = rx.recv_timeout(Duration::from_secs(2)).expect(
            "уведомление о выходе должно прийти меньше чем за 2 секунды при открытом pipe потомка",
        );
        let elapsed = started.elapsed();
        let returned_quickly = done_rx.recv_timeout(Duration::from_secs(2)).is_ok();

        killer.kill_now();
        let _ = stdout_reader.join();
        let _ = stderr_reader.join();
        finish
            .join()
            .expect("поток фиксации выхода не должен паниковать");

        assert!(
            elapsed < Duration::from_secs(2),
            "уведомление о выходе пришло слишком поздно: {elapsed:?}"
        );
        assert!(
            returned_quickly,
            "фиксация выхода не должна ждать завершения читателей stdout и stderr"
        );
        assert!(payload.success, "успешный выход должен дать success true");
        assert_eq!(payload.username, username);
        assert!(
            exited_flag.load(Ordering::Relaxed),
            "после фиксации выхода exited_flag должен стать true"
        );
    }

    #[test]
    fn exit_clears_session_and_allows_relaunch() {
        let _guard = lock_game_registry_tests();
        let _cleanup = RegistryCleanup;
        GAME_SESSIONS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();

        let username = "ReloadPlayer";
        #[cfg(unix)]
        let child = Command::new("sh")
            .args(["-c", "exit 0"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("запуск короткоживущего процесса");
        #[cfg(target_os = "windows")]
        let child = Command::new("cmd")
            .args(["/C", "exit", "0"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("запуск короткоживущего процесса");
        let (shared, launcher_terminated) =
            register_game_session(child, username, "ReloadProj").expect("регистрация сессии");
        assert!(game_running(), "зарегистрированная сессия видна реестру");
        let status = {
            let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
            guard.wait()
        };

        let process = GameProcess::new(0);
        let exited = process.exited_flag();
        let exit_status = Arc::new(StdMutex::new(None));
        let last_output = Arc::new(StdMutex::new(VecDeque::new()));
        let calls = Arc::new(AtomicUsize::new(0));
        let callback_calls = Arc::clone(&calls);
        let payloads = Arc::new(StdMutex::new(Vec::new()));
        let callback_payloads = Arc::clone(&payloads);
        finish_game_exit(
            status,
            &last_output,
            &exited,
            &exit_status,
            &shared,
            &launcher_terminated,
            username,
            move |payload| {
                callback_calls.fetch_add(1, Ordering::SeqCst);
                callback_payloads
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((payload.success, payload.username));
            },
        );

        assert!(
            exited.load(Ordering::Relaxed),
            "после фиксации выхода exited_flag должен стать true"
        );
        assert!(!game_running(), "после выхода запись сессии очищается");
        ensure_session_free(username).expect("повторный запуск с тем же аккаунтом разрешён");
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "колбэк уведомления обязан вызваться ровно один раз"
        );
        let recorded = payloads.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(recorded.len(), 1, "payload уведомления передан один раз");
        assert!(recorded[0].0, "успешный выход должен дать success true");
        assert_eq!(recorded[0].1, username);
    }
}
