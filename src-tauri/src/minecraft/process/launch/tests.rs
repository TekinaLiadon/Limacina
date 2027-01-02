use super::*;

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

mod game_exit_tests {
    use super::{finish_game_exit, GameExitPayload, GameProcess};
    #[cfg(unix)]
    use crate::minecraft::process::output::spawn_output_reader;
    use crate::minecraft::process::session::{register_game_session, GAME_SESSIONS};
    use crate::minecraft::process::{ensure_session_free, game_running};
    use crate::test_support::lock_game_registry_tests;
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

    #[test]
    fn game_exit_payload_new_sets_all_fields() {
        let exited =
            GameExitPayload::new(false, Some(137), Some("Причина".to_string()), "Steve", true);
        assert!(!exited.success);
        assert_eq!(exited.code, Some(137));
        assert_eq!(exited.reason.as_deref(), Some("Причина"));
        assert_eq!(exited.username, "Steve");
        assert!(exited.killed_by_launcher);

        let crashed = GameExitPayload::new(true, None, None, "Alex".to_string(), false);
        assert!(crashed.success);
        assert_eq!(crashed.code, None);
        assert_eq!(crashed.reason, None);
        assert_eq!(crashed.username, "Alex");
        assert!(!crashed.killed_by_launcher);
    }
}
