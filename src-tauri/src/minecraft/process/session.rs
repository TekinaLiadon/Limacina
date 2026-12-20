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
pub(crate) fn lock_game_registry_tests() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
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
mod kill_process_tests {
    use super::{
        aggregated_kill_error, ensure_session_free, game_running, game_usernames, kill_and_reap,
        kill_game_process, lock_game_registry_tests, mark_game_finalized, register_game_session,
        remove_game_session, GAME_SESSIONS,
    };
    use crate::minecraft::process::GameExitPayload;
    use crate::utils::errors::LauncherError;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex as StdMutex};
    use std::time::Duration;

    fn reset_registry() {
        GAME_SESSIONS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    fn lock_child(
        child: &Arc<StdMutex<std::process::Child>>,
    ) -> std::sync::MutexGuard<'_, std::process::Child> {
        child.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(unix)]
    fn spawn_helper() -> std::process::Child {
        std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("запуск тестового процесса")
    }

    #[cfg(target_os = "linux")]
    fn process_state(pid: u32) -> Option<char> {
        std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .ok()
            .and_then(|stat| {
                let after_comm = stat.rsplit(')').next()?;
                after_comm.split_whitespace().next()?.chars().next()
            })
    }

    #[test]
    fn aggregated_kill_error_reports_every_failure() {
        assert!(aggregated_kill_error(&[]).is_ok());

        let error = aggregated_kill_error(&[
            "PID 10: не удалось завершить: boom".to_string(),
            "PID 11: не удалось получить статус процесса игры: gone".to_string(),
        ])
        .expect_err("при неудачах завершения должна возвращаться агрегированная ошибка");

        let text = error.to_string();
        assert!(
            text.contains("Не удалось завершить процесс игры"),
            "ошибка должна объяснять общий сбой: {text}"
        );
        assert!(text.contains("PID 10"), "первая неудача: {text}");
        assert!(
            text.contains("PID 11"),
            "вторая неудача не потеряна: {text}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn kill_and_reap_terminates_child_without_zombie() {
        let mut child = spawn_helper();
        let pid = child.id();

        kill_and_reap(&mut child);

        assert!(
            child.try_wait().is_ok(),
            "опрос переапанного процесса не должен давать ошибок"
        );
        #[cfg(target_os = "linux")]
        assert!(
            process_state(pid).is_none(),
            "после kill+wait процесс не должен оставаться в таблице процессов как зомби (pid {pid})"
        );
    }

    #[test]
    fn exit_payload_reports_launcher_termination_explicitly() {
        let terminated = serde_json::to_value(GameExitPayload {
            success: false,
            code: Some(1),
            reason: None,
            username: "Steve".to_string(),
            killed_by_launcher: true,
        })
        .expect("payload сериализуется");
        assert_eq!(terminated["success"], false);
        assert_eq!(terminated["code"], 1);
        assert_eq!(
            terminated["killedByLauncher"], true,
            "признак завершения из лаунчера должен доходить до фронтенда явно"
        );

        let crashed = serde_json::to_value(GameExitPayload {
            success: false,
            code: Some(-1),
            reason: Some("Причина".to_string()),
            username: "Alex".to_string(),
            killed_by_launcher: false,
        })
        .expect("payload сериализуется");
        assert_eq!(crashed["success"], false);
        assert_eq!(crashed["reason"], "Причина");
        assert_eq!(
            crashed["killedByLauncher"], false,
            "самостоятельное падение игры не помечается как завершение из лаунчера"
        );
    }

    #[test]
    fn kill_reports_missing_game() {
        let _guard = lock_game_registry_tests();
        reset_registry();

        let error =
            kill_game_process().expect_err("без зарегистрированного процесса должна быть ошибка");

        assert!(
            error.to_string().contains("Игра не запущена"),
            "ошибка должна называть причину: {error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn session_free_guard_is_per_account() {
        let _guard = lock_game_registry_tests();
        reset_registry();

        ensure_session_free("Steve").expect("без сессий запуск разрешён любому аккаунту");

        let (first, _) =
            register_game_session(spawn_helper(), "Steve", "KillProj").expect("регистрация");
        assert!(game_running());

        let error = ensure_session_free("Steve")
            .expect_err("повторный запуск того же аккаунта отклоняется");
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::GameProcess(_))
            ),
            "ожидается GameProcess: {error}"
        );
        assert!(
            error.to_string().contains("с аккаунта Steve"),
            "ошибка должна называть аккаунт: {error}"
        );

        ensure_session_free("Alex").expect("другой аккаунт запускается параллельно");

        let exited = AtomicBool::new(false);
        mark_game_finalized(&exited, &first);
        assert!(exited.load(Ordering::Relaxed));
        assert!(!game_running());
        ensure_session_free("Steve").expect("после выхода сессия аккаунта снова свободна");

        let _ = lock_child(&first).kill();
    }

    #[cfg(unix)]
    #[test]
    fn usernames_list_all_registered_sessions() {
        let _guard = lock_game_registry_tests();
        reset_registry();

        let (first, _) =
            register_game_session(spawn_helper(), "Steve", "KillProj").expect("регистрация Steve");
        let (second, _) =
            register_game_session(spawn_helper(), "Alex", "KillProj").expect("регистрация Alex");

        assert_eq!(
            game_usernames(),
            vec!["Steve".to_string(), "Alex".to_string()]
        );

        remove_game_session(&first);
        assert_eq!(
            game_usernames(),
            vec!["Alex".to_string()],
            "выход первой игры не трогает вторую"
        );
        assert!(game_running(), "реестр держит вторую сессию");

        remove_game_session(&second);
        assert!(game_usernames().is_empty());
        assert!(!game_running());

        let _ = lock_child(&first).kill();
        let _ = lock_child(&second).kill();
    }

    #[cfg(unix)]
    #[test]
    fn registry_removal_only_accepts_own_handle() {
        let _guard = lock_game_registry_tests();
        reset_registry();

        let (registered, _) =
            register_game_session(spawn_helper(), "Steve", "KillProj").expect("первая регистрация");
        let foreign = Arc::new(StdMutex::new(spawn_helper()));

        remove_game_session(&foreign);
        assert!(game_running(), "чужой хендл не должен очищать реестр");

        remove_game_session(&registered);
        assert!(!game_running(), "свой хендл очищает реестр");

        let _ = lock_child(&registered).kill();
        let _ = lock_child(&foreign).kill();
    }

    #[cfg(unix)]
    #[test]
    fn same_username_registration_returns_orphan_for_cleanup() {
        let _guard = lock_game_registry_tests();
        reset_registry();

        let (first, _) =
            register_game_session(spawn_helper(), "Steve", "KillProj").expect("первая регистрация");

        let mut orphan = register_game_session(spawn_helper(), "Steve", "KillProj")
            .expect_err("второй процесс того же аккаунта должен отклоняться");
        let _ = orphan.kill();
        let _ = orphan.wait();

        let (second, _) = register_game_session(spawn_helper(), "Alex", "KillProj")
            .expect("другой аккаунт регистрируется");

        assert_eq!(game_usernames().len(), 2, "реестр держит обе сессии");

        let _ = lock_child(&first).kill();
        let _ = lock_child(&second).kill();
    }

    #[cfg(unix)]
    #[test]
    fn kill_terminates_all_registered_processes() {
        let _guard = lock_game_registry_tests();
        reset_registry();

        let first = Arc::new(StdMutex::new(spawn_helper()));
        let second = Arc::new(StdMutex::new(spawn_helper()));
        let first_terminated = Arc::new(AtomicBool::new(false));
        let second_terminated = Arc::new(AtomicBool::new(false));
        {
            let mut registry = GAME_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
            registry.push(super::RegisteredGame {
                child: Arc::clone(&first),
                username: "Steve".to_string(),
                project: "KillProj".to_string(),
                launcher_terminated: Arc::clone(&first_terminated),
            });
            registry.push(super::RegisteredGame {
                child: Arc::clone(&second),
                username: "Alex".to_string(),
                project: "KillProj".to_string(),
                launcher_terminated: Arc::clone(&second_terminated),
            });
        }

        kill_game_process().expect("принудительное завершение должно срабатывать");

        for child in [&first, &second] {
            let mut exited = false;
            for _ in 0..50 {
                let status = lock_child(child)
                    .try_wait()
                    .expect("опрос статуса процесса");
                if status.is_some() {
                    exited = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            assert!(exited, "оба процесса должны завершиться после kill");
        }
        assert!(
            first_terminated.load(Ordering::Relaxed) && second_terminated.load(Ordering::Relaxed),
            "kill из лаунчера должен помечать обе сессии как завершённые принудительно"
        );
        assert!(game_running(), "реестр очищают wait-потоки, а не сам kill");

        reset_registry();
    }

    #[cfg(unix)]
    #[test]
    fn kill_continues_past_already_exited_session() {
        let _guard = lock_game_registry_tests();
        reset_registry();

        let (exited, exited_terminated) = register_game_session(
            std::process::Command::new("sleep")
                .arg("0")
                .spawn()
                .expect("запуск короткоживущего процесса"),
            "Steve",
            "KillProj",
        )
        .expect("регистрация завершившейся сессии");
        lock_child(&exited)
            .wait()
            .expect("естественный выход первой игры");

        let live = Arc::new(StdMutex::new(spawn_helper()));
        let live_terminated = Arc::new(AtomicBool::new(false));
        {
            let mut registry = GAME_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
            registry.push(super::RegisteredGame {
                child: Arc::clone(&live),
                username: "Alex".to_string(),
                project: "KillProj".to_string(),
                launcher_terminated: Arc::clone(&live_terminated),
            });
        }

        kill_game_process()
            .expect("уже завершившаяся сессия не должна прерывать завершение остальных сессий");

        let mut gone = false;
        for _ in 0..50 {
            if lock_child(&live)
                .try_wait()
                .expect("опрос статуса процесса")
                .is_some()
            {
                gone = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(
            gone,
            "живая сессия после уже завершившейся должна быть завершена"
        );
        assert!(
            !exited_terminated.load(Ordering::Relaxed),
            "уже завершившаяся игра не помечается как завершённая лаунчером"
        );
        assert!(
            live_terminated.load(Ordering::Relaxed),
            "живая сессия помечается как завершённая лаунчером"
        );

        remove_game_session(&exited);
        remove_game_session(&live);
    }

    #[cfg(unix)]
    #[test]
    fn kill_after_natural_exit_is_not_an_error() {
        let _guard = lock_game_registry_tests();
        reset_registry();

        let (shared, launcher_terminated) = register_game_session(
            std::process::Command::new("sleep")
                .arg("0")
                .spawn()
                .expect("запуск короткоживущего процесса"),
            "Steve",
            "KillProj",
        )
        .expect("регистрация");

        let status = lock_child(&shared)
            .wait()
            .expect("естественный выход процесса");
        assert!(status.success());

        kill_game_process().expect(
            "kill по уже завершившейся игре не должен давать ошибку и не должен бить по чужому процессу",
        );
        assert!(
            !launcher_terminated.load(Ordering::Relaxed),
            "естественный выход не должен помечаться как завершение из лаунчера"
        );

        remove_game_session(&shared);
    }
}

#[cfg(test)]
mod project_game_username_tests {
    use super::{lock_game_registry_tests, project_game_username, TestGameSessionGuard};

    #[test]
    fn project_game_username_matches_only_own_project_and_clears_on_exit() {
        let _guard = lock_game_registry_tests();

        assert_eq!(
            project_game_username("RegistryProj"),
            None,
            "без сессий у проекта нет запущенной игры"
        );

        let session = TestGameSessionGuard::acquire("RegistryProj", "RegistryPlayer");
        assert_eq!(
            project_game_username("RegistryProj").as_deref(),
            Some("RegistryPlayer")
        );
        assert_eq!(
            project_game_username("OtherProj"),
            None,
            "игра другого проекта не матчится"
        );

        drop(session);
        assert_eq!(
            project_game_username("RegistryProj"),
            None,
            "завершённая сессия снимается с реестра"
        );
    }

    #[test]
    fn project_game_username_reports_first_session_of_many() {
        let _guard = lock_game_registry_tests();

        let first = TestGameSessionGuard::acquire("CrowdProj", "FirstPlayer");
        let second = TestGameSessionGuard::acquire("CrowdProj", "SecondPlayer");

        let reported = project_game_username("CrowdProj").expect("сессия проекта найдена");
        assert!(
            reported == "FirstPlayer" || reported == "SecondPlayer",
            "сообщается одна из запущенных сессий проекта: {reported}"
        );

        drop(second);
        drop(first);
        assert_eq!(project_game_username("CrowdProj"), None);
    }
}
