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
use crate::utils::last_lines;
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

impl GameExitPayload {
    fn new(
        success: bool,
        code: Option<i32>,
        reason: Option<String>,
        username: impl Into<String>,
        killed_by_launcher: bool,
    ) -> Self {
        Self {
            success,
            code,
            reason,
            username: username.into(),
            killed_by_launcher,
        }
    }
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
        let text = log.iter().cloned().collect::<Vec<String>>().join("\n");
        last_lines(&text, ERROR_TAIL_LINES)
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
            let payload = GameExitPayload::new(
                status.success(),
                status.code(),
                reason,
                username,
                launcher_terminated.load(AtomicOrdering::Relaxed),
            );
            (Some(status.to_string()), payload)
        }
        Err(e) => {
            log_err!("Ошибка ожидания процесса: {}", e);
            (
                Some(format!("ошибка ожидания: {}", e)),
                GameExitPayload::new(
                    false,
                    None,
                    None,
                    username,
                    launcher_terminated.load(AtomicOrdering::Relaxed),
                ),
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
            GameExitPayload::new(false, None, None, self.username.clone(), false),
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
mod tests;
