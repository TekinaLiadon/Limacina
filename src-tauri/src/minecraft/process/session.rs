use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex as StdMutex};

#[cfg(test)]
use std::process::{Command, Stdio};

use crate::log_info;
use crate::utils::errors::LauncherError;

pub(super) type SharedGameChild = Arc<StdMutex<std::process::Child>>;
pub(super) type LauncherTerminated = Arc<AtomicBool>;

pub(super) struct RegisteredGame {
    child: SharedGameChild,
    username: String,
    project: String,
    launcher_terminated: LauncherTerminated,
}

pub(super) static GAME_SESSIONS: StdMutex<Vec<RegisteredGame>> = StdMutex::new(Vec::new());

pub fn game_running() -> bool {
    !GAME_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_empty()
}

pub fn game_usernames() -> Vec<String> {
    GAME_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|game| game.username.clone())
        .collect()
}

pub fn project_game_username(project: &str) -> Option<String> {
    GAME_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|game| game.project == project)
        .map(|game| game.username.clone())
}

pub fn ensure_session_free(username: &str) -> Result<()> {
    let taken = GAME_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|game| game.username == username);
    if taken {
        return Err(LauncherError::GameProcess(format!(
            "Игра уже запущена с аккаунта {username}, завершите его сессию перед новым запуском"
        ))
        .into());
    }
    Ok(())
}

pub(super) fn register_game_session(
    child: std::process::Child,
    username: &str,
    project: &str,
) -> std::result::Result<(SharedGameChild, LauncherTerminated), std::process::Child> {
    let mut registry = GAME_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    if registry.iter().any(|game| game.username == username) {
        return Err(child);
    }
    let shared = Arc::new(StdMutex::new(child));
    let launcher_terminated = Arc::new(AtomicBool::new(false));
    registry.push(RegisteredGame {
        child: Arc::clone(&shared),
        username: username.to_string(),
        project: project.to_string(),
        launcher_terminated: Arc::clone(&launcher_terminated),
    });
    Ok((shared, launcher_terminated))
}

pub(super) fn remove_game_session(child: &SharedGameChild) {
    let mut registry = GAME_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    registry.retain(|game| !Arc::ptr_eq(&game.child, child));
}

pub(super) fn mark_game_finalized(exited: &AtomicBool, child: &SharedGameChild) {
    exited.store(true, AtomicOrdering::Relaxed);
    remove_game_session(child);
}

pub(super) fn kill_and_reap(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
fn spawn_dummy_process() -> std::process::Child {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("cmd");
        command.args(["/C", "ping", "-n", "120", "127.0.0.1"]);
        command
    };
    #[cfg(not(target_os = "windows"))]
    let mut command = {
        let mut command = Command::new("sleep");
        command.arg("120");
        command
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("запуск тестового процесса-заглушки")
}

#[cfg(test)]
pub(crate) struct TestGameSessionGuard {
    child: SharedGameChild,
}

#[cfg(test)]
impl TestGameSessionGuard {
    pub(crate) fn acquire(project: &str, username: &str) -> Self {
        let child = spawn_dummy_process();
        let (shared, _) = match register_game_session(child, username, project) {
            Ok(session) => session,
            Err(mut orphan) => {
                kill_and_reap(&mut orphan);
                panic!("регистрация тестовой сессии {username} не удалась");
            }
        };
        Self { child: shared }
    }
}

#[cfg(test)]
impl Drop for TestGameSessionGuard {
    fn drop(&mut self) {
        let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
        kill_and_reap(&mut child);
        remove_game_session(&self.child);
    }
}

fn terminate_session_child(
    child: &SharedGameChild,
    launcher_terminated: &LauncherTerminated,
) -> Option<String> {
    let mut guard = child.lock().unwrap_or_else(|e| e.into_inner());
    match guard.try_wait() {
        Ok(Some(_)) => {
            log_info!("Игра уже завершилась, принудительное завершение не требуется");
            None
        }
        Ok(None) => {
            let pid = guard.id();
            if let Err(e) = guard.kill() {
                return Some(format!("PID {pid}: не удалось завершить: {e}"));
            }
            launcher_terminated.store(true, AtomicOrdering::Relaxed);
            log_info!("Процесс игры принудительно завершён (PID {pid})");
            None
        }
        Err(e) => Some(format!(
            "PID {}: не удалось получить статус процесса игры: {e}",
            guard.id()
        )),
    }
}

fn aggregated_kill_error(failures: &[String]) -> Result<()> {
    if failures.is_empty() {
        return Ok(());
    }
    Err(LauncherError::GameProcess(format!(
        "Не удалось завершить процесс игры: {}",
        failures.join("\n")
    ))
    .into())
}

pub fn kill_game_process_for(username: &str) -> Result<()> {
    let session = GAME_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|game| game.username == username)
        .map(|game| {
            (
                Arc::clone(&game.child),
                Arc::clone(&game.launcher_terminated),
            )
        });
    let Some((child, launcher_terminated)) = session else {
        return Ok(());
    };
    if let Some(failure) = terminate_session_child(&child, &launcher_terminated) {
        return aggregated_kill_error(&[failure]);
    }
    Ok(())
}

pub fn kill_game_process() -> Result<()> {
    let sessions = GAME_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|game| {
            (
                Arc::clone(&game.child),
                Arc::clone(&game.launcher_terminated),
            )
        })
        .collect::<Vec<_>>();
    if sessions.is_empty() {
        return Err(LauncherError::InvalidInput("Игра не запущена".to_string()).into());
    }
    let mut failures: Vec<String> = Vec::new();
    for (child, launcher_terminated) in &sessions {
        if let Some(failure) = terminate_session_child(child, launcher_terminated) {
            failures.push(failure);
        }
    }
    aggregated_kill_error(&failures)
}

#[cfg(test)]
mod tests;
