use super::*;

mod test_fixtures {
    use crate::auth::storage;
    use crate::test_support::{rotation_payload, seed_online_project};
    use mockito::{Mock, ServerGuard};

    pub(super) async fn seed_online_refresh_token(
        server_url: &str,
        project: &str,
        username: &str,
        token: &str,
    ) {
        seed_online_project(project, server_url).await;
        storage::save_fallback(project, username, "refresh_token", token)
            .expect("сохранение токена");
    }

    pub(super) async fn patch_password_mock(
        server: &mut ServerGuard,
        access: &str,
        refresh: &str,
    ) -> Mock {
        server
            .mock("PATCH", "/v1/common/auth/password")
            .with_status(200)
            .with_body(rotation_payload(access, refresh))
            .create_async()
            .await
    }

    pub(super) async fn invalidate_mock(server: &mut ServerGuard) -> Mock {
        server
            .mock("POST", "/v1/common/auth/invalidate")
            .with_status(200)
            .create_async()
            .await
    }
}

mod account_flow_tests {
    use super::test_fixtures::{invalidate_mock, patch_password_mock, seed_online_refresh_token};
    use super::{
        auth_refresh_flow, auth_target, change_password_flow, change_password_session,
        delete_account_flow, login_account, register_account, restore_and_persist_session,
        transient_refresh_failure, wipe_project_credentials,
    };
    use crate::auth::generate_offline_uuid;
    use crate::auth::storage;
    use crate::auth::OFFLINE_ACCESS_TOKEN;
    use crate::state::dto::GlobalState;
    use crate::test_support::{
        offline_global_state, rotation_payload, seed_offline_project, seed_online_project,
        state_with_session, ConfigFileGuard, LauncherDirGuard, MockEnv,
    };
    use crate::utils::errors::LauncherError;
    use mockito::{Matcher, Server};
    use serde_json::json;
    use tokio::sync::Mutex;

    fn offline_state(project_name: &str) -> Mutex<GlobalState> {
        offline_global_state(project_name)
    }

    async fn assert_trimmed_offline_session(state: &Mutex<GlobalState>) {
        let guard = state.lock().await;
        let session = guard.session.as_ref().expect("сессия");
        assert_eq!(session.username, "Steve", "ник должен тримиться");
        assert_eq!(
            session.uuid,
            generate_offline_uuid("Steve"),
            "uuid должен считаться от тримнутого ника"
        );
    }

    #[tokio::test]
    async fn offline_login_trims_username_and_respects_remember_me() {
        let dir = LauncherDirGuard::acquire("auth_offline_trim").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        seed_offline_project("OffProj").await;
        let state = offline_state("OffProj");

        login_account(&state, "OffProj", "  Steve  ", "ignored", true)
            .await
            .expect("офлайн-вход");

        assert_trimmed_offline_session(&state).await;
        let guard = state.lock().await;
        assert_eq!(
            guard
                .launcher_config
                .as_ref()
                .expect("конфиг лаунчера")
                .get_logins("OffProj"),
            vec!["Steve".to_string()],
            "логин должен сохраняться при remember_me"
        );
    }

    #[tokio::test]
    async fn corrupt_offline_config_login_stays_offline() {
        let dir = LauncherDirGuard::acquire("auth_offline_corrupt_config").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        seed_offline_project("OffProj").await;
        let config_dir = dir.root().join("project").join("config");
        std::fs::write(
            config_dir.join("OffProj.toml"),
            "projectName = \"OffProj\"\nonline = false\nnot [valid toml",
        )
        .expect("порча конфига офлайн-проекта");
        let state = offline_state("OffProj");

        login_account(&state, "OffProj", "  Steve  ", "", true)
            .await
            .expect("битый офлайн-конфиг не должен уводить вход в онлайн");

        {
            let guard = state.lock().await;
            let session = guard.session.as_ref().expect("сессия");
            assert_eq!(
                session.access_token, OFFLINE_ACCESS_TOKEN,
                "офлайн-вход не должен получать серверный токен"
            );
        }
        assert_trimmed_offline_session(&state).await;

        let recovered = std::fs::read_to_string(config_dir.join("OffProj.toml"))
            .expect("восстановленный конфиг должен персиститься");
        assert!(
            recovered.contains("online = false"),
            "восстановленный дефолт должен сохранять офлайн-тип: {recovered}"
        );
    }

    #[tokio::test]
    async fn offline_login_without_remember_me_drops_saved_login() {
        let dir = LauncherDirGuard::acquire("auth_offline_no_remember").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        seed_offline_project("OffProj").await;
        let state = offline_state("OffProj");

        login_account(&state, "OffProj", "Steve", "ignored", false)
            .await
            .expect("офлайн-вход");

        let guard = state.lock().await;
        assert_eq!(
            guard.session.as_ref().expect("сессия").username,
            "Steve",
            "вход без remember_me всё равно выполняется"
        );
        assert!(
            guard
                .launcher_config
                .as_ref()
                .expect("конфиг лаунчера")
                .get_logins("OffProj")
                .is_empty(),
            "логин не должен сохраняться без remember_me"
        );
    }

    #[tokio::test]
    async fn offline_login_rejects_blank_username() {
        let dir = LauncherDirGuard::acquire("auth_offline_blank").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        seed_offline_project("OffProj").await;
        let state = offline_state("OffProj");

        let error = login_account(&state, "OffProj", "   ", "ignored", true)
            .await
            .expect_err("пустой ник должен отклоняться");

        assert!(
            error.to_string().contains("Введите ник"),
            "ожидается UsernameEmpty: {error}"
        );
        assert!(
            state.lock().await.session.is_none(),
            "сессия не должна создаваться"
        );
    }

    #[tokio::test]
    async fn auth_refresh_rejects_blank_username_offline() {
        let dir = LauncherDirGuard::acquire("auth_refresh_blank").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        seed_offline_project("OffProj").await;
        let state = offline_state("OffProj");

        let error = auth_refresh_flow(&state, "OffProj", "   ")
            .await
            .expect_err("пустой ник должен отклоняться");

        assert!(
            error.to_string().contains("Введите ник"),
            "ожидается UsernameEmpty: {error}"
        );
        assert!(
            state.lock().await.session.is_none(),
            "сессия с uuid от пустого ника не должна создаваться"
        );
    }

    #[tokio::test]
    async fn auth_refresh_trims_username_offline() {
        let dir = LauncherDirGuard::acquire("auth_refresh_trim").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        seed_offline_project("OffProj").await;
        let state = offline_state("OffProj");

        auth_refresh_flow(&state, "OffProj", "  Steve  ")
            .await
            .expect("офлайн-refresh");

        assert_trimmed_offline_session(&state).await;
    }

    #[tokio::test]
    async fn auth_target_trims_username_and_loads_project() {
        let _guard = LauncherDirGuard::acquire("auth_target_loads_project").await;
        seed_offline_project("OffProj").await;

        let (username, project) = auth_target("OffProj", "  Steve  ")
            .await
            .expect("цель входа должна загружаться");

        assert_eq!(username, "Steve", "ник должен тримиться");
        assert_eq!(project.project_name, "OffProj");
        assert!(!project.online, "должен вернуться конфиг проекта с диска");
    }

    #[tokio::test]
    async fn auth_target_rejects_blank_username() {
        let error = auth_target("TestProj", "   ")
            .await
            .expect_err("пустой ник должен отклоняться");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::UsernameEmpty)
            ),
            "ожидается UsernameEmpty: {error}"
        );
    }

    #[test]
    fn transient_refresh_failure_wraps_untyped_error_with_retry_context() {
        let error = transient_refresh_failure(anyhow::anyhow!("сбой сети"), "лог сбоя")
            .expect_err("ошибка должна вернуться");

        let message = format!("{error:#}");
        assert!(
            message.contains(
                "Не удалось обновить сессию. Проверьте подключение к серверу и повторите попытку"
            ),
            "ожидается контекст повтора: {message}"
        );
        assert!(
            error.chain().any(|cause| matches!(
                cause.downcast_ref::<LauncherError>(),
                Some(LauncherError::AuthServer(_))
            )),
            "невидимый сбой должен классифицироваться как AuthServer: {message}"
        );
    }

    #[test]
    fn transient_refresh_failure_keeps_typed_error() {
        let error = transient_refresh_failure(anyhow::Error::new(LauncherError::Cancelled), "лог")
            .expect_err("ошибка должна вернуться");

        assert!(
            error.chain().any(|cause| matches!(
                cause.downcast_ref::<LauncherError>(),
                Some(LauncherError::Cancelled)
            )),
            "типизированная ошибка должна сохраняться: {error:#}"
        );
        assert!(
            !error.chain().any(|cause| matches!(
                cause.downcast_ref::<LauncherError>(),
                Some(LauncherError::AuthServer(_))
            )),
            "типизированная ошибка не должна подменяться на AuthServer: {error:#}"
        );
        assert!(error.to_string().contains("Не удалось обновить сессию"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn concurrent_change_password_and_refresh_keep_valid_token() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("auth_flow_concurrent_password").await;
        let project = "FlowProj";
        let username = "Steve";

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища перед тестом");

        let payload = rotation_payload("access-mid", "tok-mid");
        let (first_part, second_part) = payload.split_at(payload.len() / 2);
        let (first_part, second_part) = (first_part.to_string(), second_part.to_string());
        let slow_refresh = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-old"}).to_string(),
            ))
            .with_status(200)
            .with_chunked_body(move |writer| {
                writer.write_all(first_part.as_bytes())?;
                std::thread::sleep(std::time::Duration::from_millis(300));
                writer.write_all(second_part.as_bytes())?;
                Ok(())
            })
            .create_async()
            .await;
        let password_change = patch_password_mock(&mut server, "access-new", "tok-new").await;

        seed_online_refresh_token(&server.url(), project, username, "tok-old").await;

        let mut refresh_task = {
            let project = project.to_string();
            let username = username.to_string();
            tokio::spawn(
                async move { restore_and_persist_session(&project, &username, None).await },
            )
        };
        let wait_deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !slow_refresh.matched() {
            if std::time::Instant::now() >= wait_deadline {
                let refresh_result = (&mut refresh_task).await;
                panic!(
                    "задача refresh не дошла до сервера: {:?}",
                    refresh_result.map(|inner| inner.map(|_| ()).map_err(|e| format!("{e:#}")))
                );
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        let password_task = {
            let project = project.to_string();
            let username = username.to_string();
            tokio::spawn(async move {
                change_password_session(&project, &username, "access-1", "old-pass", "new-pass")
                    .await
            })
        };

        refresh_task
            .await
            .expect("задача refresh")
            .expect("refresh должен пройти");
        password_task
            .await
            .expect("задача change_password")
            .expect("смена пароля должна пройти");

        password_change.assert_async().await;
        let token = storage::get_credential(project, username, "refresh_token")
            .await
            .expect("токен должен остаться на диске");
        assert_eq!(
            token, "tok-new",
            "на диске должен остаться токен ротации смены пароля"
        );

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища после теста");
    }

    struct PasswordChangeEnv {
        _config_guard: ConfigFileGuard,
        _dir: LauncherDirGuard,
        _server: mockito::ServerGuard,
        login: mockito::Mock,
        password_change: mockito::Mock,
        state: Mutex<GlobalState>,
    }

    async fn password_change_env(label: &str) -> PasswordChangeEnv {
        let MockEnv { dir, mut server } = MockEnv::acquire(label).await;
        let config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        let project = "PwdProj";
        let username = "Steve";

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища перед тестом");
        let login = server
            .mock("POST", "/v1/common/auth/login")
            .with_status(200)
            .with_body(rotation_payload("access-1", "tok-old"))
            .create_async()
            .await;
        let password_change = patch_password_mock(&mut server, "access-new", "tok-new").await;

        seed_online_project(project, &server.url()).await;
        let state = state_with_session(username, project);

        PasswordChangeEnv {
            _config_guard: config_guard,
            _dir: dir,
            _server: server,
            login,
            password_change,
            state,
        }
    }

    #[tokio::test]
    async fn remembered_login_persists_only_refresh_token() {
        let env = password_change_env("auth_flow_login_composition").await;
        let project = "PwdProj";
        let username = "Steve";

        login_account(&env.state, project, username, "old-pass", true)
            .await
            .expect("вход с запоминанием");

        env.login.assert_async().await;
        assert_eq!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .expect("вход с запоминанием должен сохранять токен"),
            "tok-old"
        );
        assert!(
            storage::get_credential(project, username, "uuid")
                .await
                .is_err(),
            "uuid не должен записываться в хранилище: состав хранилища после входа — только refresh_token"
        );

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища после теста");
    }

    #[tokio::test]
    async fn change_password_after_remembered_login_updates_stored_token() {
        let env = password_change_env("auth_flow_password_remembered").await;
        let project = "PwdProj";
        let username = "Steve";

        login_account(&env.state, project, username, "old-pass", true)
            .await
            .expect("вход с запоминанием");

        assert_eq!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .expect("вход с запоминанием должен сохранять токен"),
            "tok-old"
        );

        change_password_session(project, username, "access-1", "old-pass", "new-pass")
            .await
            .expect("смена пароля");

        env.login.assert_async().await;
        env.password_change.assert_async().await;
        assert_eq!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .expect("существующая запись должна обновиться ротированным токеном"),
            "tok-new"
        );

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища после теста");
    }

    #[tokio::test]
    async fn change_password_after_unremembered_login_creates_no_entry() {
        let env = password_change_env("auth_flow_password_unremembered").await;
        let project = "PwdProj";
        let username = "Steve";

        login_account(&env.state, project, username, "old-pass", false)
            .await
            .expect("вход без запоминания");

        env.login.assert_async().await;
        assert!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .is_err(),
            "вход без запоминания не должен оставлять токен"
        );

        change_password_session(project, username, "access-1", "old-pass", "new-pass")
            .await
            .expect("смена пароля");

        env.password_change.assert_async().await;
        assert!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .is_err(),
            "смена пароля после входа без запоминания не должна создавать запись токена"
        );
        assert!(
            storage::get_credential(project, username, "uuid")
                .await
                .is_err(),
            "запись uuid не должна создаваться сменой пароля"
        );

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища после теста");
    }

    #[tokio::test]
    async fn change_password_flow_updates_session() {
        let env = password_change_env("auth_flow_password_session").await;
        let project = "PwdProj";

        change_password_flow(&env.state, project, "old-pass", "new-pass")
            .await
            .expect("смена пароля");

        env.password_change.assert_async().await;
        let guard = env.state.lock().await;
        let session = guard.session.as_ref().expect("сессия");
        assert_eq!(session.access_token, "access-new");
        assert_eq!(session.uuid, "uuid-1");
        assert_eq!(session.username, "Steve");
        assert_eq!(session.project_name, project);
    }

    #[tokio::test]
    async fn change_password_rejects_short_and_unchanged_passwords_without_server() {
        let _guard = LauncherDirGuard::acquire("auth_flow_password_guards").await;
        let state = state_with_session("Steve", "TestProj");

        let short = change_password_flow(&state, "TestProj", "old-pass", "12345")
            .await
            .expect_err("короткий пароль должен отклоняться");
        assert!(
            matches!(
                short.downcast_ref::<LauncherError>(),
                Some(LauncherError::PasswordTooShort)
            ),
            "ожидается PasswordTooShort: {short}"
        );

        let same = change_password_flow(&state, "TestProj", "same-pass", "same-pass")
            .await
            .expect_err("совпадающий пароль должен отклоняться");
        assert!(
            matches!(
                same.downcast_ref::<LauncherError>(),
                Some(LauncherError::PasswordUnchanged)
            ),
            "ожидается PasswordUnchanged: {same}"
        );
    }

    #[tokio::test]
    async fn change_password_requires_session_and_rejects_offline_and_project_mismatch() {
        let _guard = LauncherDirGuard::acquire("auth_flow_password_session_guards").await;

        let no_session = Mutex::new(GlobalState::default());
        let error = change_password_flow(&no_session, "TestProj", "old-pass", "new-pass")
            .await
            .expect_err("без сессии смена пароля невозможна");
        assert!(matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::NoSession)
        ));

        let offline_state = state_with_session("Steve", "TestProj");
        offline_state
            .lock()
            .await
            .session
            .as_mut()
            .expect("сессия")
            .access_token = crate::auth::OFFLINE_ACCESS_TOKEN.to_string();
        let error = change_password_flow(&offline_state, "TestProj", "old-pass", "new-pass")
            .await
            .expect_err("офлайн-профиль не умеет менять пароль");
        assert!(matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::OfflineProfile(_))
        ));

        let state = state_with_session("Steve", "TestProj");
        let error = change_password_flow(&state, "OtherProject", "old-pass", "new-pass")
            .await
            .expect_err("чужой проект должен отклоняться");
        assert!(matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::ProjectNotSelected)
        ));
    }

    #[tokio::test]
    async fn change_password_rejects_session_from_another_project_without_server_call() {
        let _guard = LauncherDirGuard::acquire("auth_flow_password_foreign_session").await;
        let mut server = Server::new_async().await;
        let password_change = server
            .mock("PATCH", "/v1/common/auth/password")
            .expect(0)
            .create_async()
            .await;

        let state = state_with_session("Steve", "TestProj");
        state
            .lock()
            .await
            .session
            .as_mut()
            .expect("сессия")
            .project_name = "OtherProj".to_string();

        let error = change_password_flow(&state, "TestProj", "old-pass", "new-pass")
            .await
            .expect_err("сессия чужого проекта должна отклоняться");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::SessionMismatch(_, _))
            ),
            "ожидается SessionMismatch: {error}"
        );
        password_change.assert_async().await;
    }

    #[tokio::test]
    async fn keyring_save_failure_keeps_fresh_fallback_token_alive() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("auth_flow_keyring_save_failure").await;
        let project = "TestProj";
        let username = "Steve";

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища перед тестом");

        let refresh = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-fresh"}).to_string(),
            ))
            .with_status(200)
            .with_body(rotation_payload("access-2", "tok-2"))
            .expect(1)
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), project, username, "tok-old").await;
        storage::save_credential(project, username, "refresh_token", "tok-old")
            .await
            .expect("сохранение токена в keyring");
        storage::arm_keyring_save_failure();
        storage::save_credential(project, username, "refresh_token", "tok-fresh")
            .await
            .expect("сохранение при сбое keyring должно уходить в fallback");

        restore_and_persist_session(project, username, None)
            .await
            .expect("свежий fallback-токен должен восстанавливать сессию");

        refresh.assert_async().await;
        assert_eq!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .expect("токен должен остаться"),
            "tok-2",
            "валидный fallback-токен не должен затеняться и уничтожаться"
        );

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища после теста");
    }

    #[tokio::test]
    async fn login_rejects_blank_username_and_short_password_without_server() {
        let dir = LauncherDirGuard::acquire("auth_login_validation").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        let server = Server::new_async().await;
        seed_online_project("TestProj", &server.url()).await;
        let state = state_with_session("Steve", "TestProj");

        let blank = login_account(&state, "TestProj", "   ", "secret1", true)
            .await
            .expect_err("пустой ник должен отклоняться");
        assert!(
            matches!(
                blank.downcast_ref::<LauncherError>(),
                Some(LauncherError::UsernameEmpty)
            ),
            "ожидается UsernameEmpty: {blank}"
        );

        let short = login_account(&state, "TestProj", "Steve", "12345", true)
            .await
            .expect_err("короткий пароль должен отклоняться");
        assert!(
            matches!(
                short.downcast_ref::<LauncherError>(),
                Some(LauncherError::PasswordTooShort)
            ),
            "ожидается PasswordTooShort: {short}"
        );
    }

    #[tokio::test]
    async fn register_rejects_blank_username_and_short_password_and_trims_login() {
        let MockEnv { dir, mut server } = MockEnv::acquire("auth_register_validation").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        let registration = server
            .mock("POST", "/v1/common/auth/registration")
            .match_body(Matcher::PartialJsonString(
                json!({"username": "Steve", "password": "secret1"}).to_string(),
            ))
            .with_status(200)
            .with_body(rotation_payload("access-1", "refresh-1"))
            .expect(1)
            .create_async()
            .await;
        seed_online_project("TestProj", &server.url()).await;
        let state = state_with_session("Steve", "TestProj");

        let blank = register_account(&state, "TestProj", "   ", "secret1")
            .await
            .expect_err("пустой ник должен отклоняться");
        assert!(
            matches!(
                blank.downcast_ref::<LauncherError>(),
                Some(LauncherError::UsernameEmpty)
            ),
            "ожидается UsernameEmpty: {blank}"
        );

        let short = register_account(&state, "TestProj", "Steve", "12345")
            .await
            .expect_err("короткий пароль должен отклоняться");
        assert!(
            matches!(
                short.downcast_ref::<LauncherError>(),
                Some(LauncherError::PasswordTooShort)
            ),
            "ожидается PasswordTooShort: {short}"
        );

        register_account(&state, "TestProj", "  Steve  ", "secret1")
            .await
            .expect("регистрация после валидации");

        registration.assert_async().await;
        assert_eq!(
            state
                .lock()
                .await
                .launcher_config
                .as_ref()
                .expect("конфиг лаунчера")
                .get_logins("TestProj"),
            vec!["Steve".to_string()],
            "логин должен сохраняться тримнутым"
        );
    }

    #[tokio::test]
    async fn register_stores_session_and_persists_credentials() {
        let MockEnv { dir, mut server } = MockEnv::acquire("auth_register_persist").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        let registration = server
            .mock("POST", "/v1/common/auth/registration")
            .match_body(Matcher::PartialJsonString(
                json!({"username": "Newbie", "password": "secret1"}).to_string(),
            ))
            .with_status(200)
            .with_body(rotation_payload("access-reg", "refresh-reg"))
            .create_async()
            .await;
        seed_online_project("TestProj", &server.url()).await;
        let state = state_with_session("Steve", "TestProj");

        register_account(&state, "TestProj", "  Newbie  ", "secret1")
            .await
            .expect("регистрация должна логинить и сохранять токен");

        registration.assert_async().await;
        {
            let guard = state.lock().await;
            let session = guard.session.as_ref().expect("сессия после регистрации");
            assert_eq!(session.access_token, "access-reg");
            assert_eq!(session.project_name, "TestProj");
        }
        assert_eq!(
            storage::get_credential("TestProj", "Newbie", "refresh_token")
                .await
                .expect("refresh-токен должен сохраняться при регистрации"),
            "refresh-reg"
        );
        assert_eq!(
            state
                .lock()
                .await
                .launcher_config
                .as_ref()
                .expect("конфиг лаунчера")
                .get_logins("TestProj"),
            vec!["Newbie".to_string()],
            "логин должен сохраняться тримнутым"
        );

        wipe_project_credentials("TestProj", &["Newbie".to_string()])
            .await
            .expect("очистка хранилища после теста");
    }

    #[tokio::test]
    async fn change_password_finds_token_saved_under_other_username_case() {
        let env = password_change_env("auth_flow_password_username_case").await;
        let project = "PwdProj";

        login_account(&env.state, project, "steve", "old-pass", true)
            .await
            .expect("вход с запоминанием под ником в нижнем регистре");

        change_password_session(project, "Steve", "access-1", "old-pass", "new-pass")
            .await
            .expect("смена пароля должна найти сохранённый токен");

        env.login.assert_async().await;
        env.password_change.assert_async().await;
        assert_eq!(
            storage::get_credential(project, "STEVE", "refresh_token")
                .await
                .expect("ротированный токен должен сохраниться"),
            "tok-new",
            "смена пароля должна перезаписать токен, несмотря на регистр ника"
        );
    }

    #[tokio::test]
    async fn delete_account_resets_session_and_saved_login_for_current_user() {
        let MockEnv { dir, mut server } = MockEnv::acquire("auth_flow_delete_current").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        let invalidate = invalidate_mock(&mut server).await;

        seed_online_refresh_token(&server.url(), "TestProj", "Steve", "tok-del").await;

        let state = state_with_session("Steve", "TestProj");
        {
            let mut guard = state.lock().await;
            guard
                .launcher_config
                .as_mut()
                .expect("конфиг лаунчера")
                .add_login("TestProj", "Steve");
        }

        delete_account_flow(&state, "TestProj", "Steve")
            .await
            .expect("удаление аккаунта");

        invalidate.assert_async().await;
        let guard = state.lock().await;
        assert!(
            guard.session.is_none(),
            "сессия удалённого текущего пользователя должна сбрасываться"
        );
        assert!(
            guard
                .launcher_config
                .as_ref()
                .expect("конфиг лаунчера")
                .get_logins("TestProj")
                .is_empty(),
            "сохранённый логин удалённого аккаунта должен убираться"
        );
        drop(guard);
        assert!(
            storage::get_credential("TestProj", "Steve", "refresh_token")
                .await
                .is_err(),
            "креденшелы удалённого аккаунта должны быть стёрты"
        );
    }

    #[tokio::test]
    async fn delete_account_keeps_session_for_other_user() {
        let MockEnv { dir, mut server } = MockEnv::acquire("auth_flow_delete_other").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        let invalidate = invalidate_mock(&mut server).await;

        seed_online_refresh_token(&server.url(), "TestProj", "Alex", "tok-alex").await;

        let state = state_with_session("Steve", "TestProj");

        delete_account_flow(&state, "TestProj", "Alex")
            .await
            .expect("удаление аккаунта");

        invalidate.assert_async().await;
        assert!(
            state.lock().await.session.is_some(),
            "сессия другого пользователя не должна сбрасываться"
        );
        assert!(
            storage::get_credential("TestProj", "Alex", "refresh_token")
                .await
                .is_err(),
            "креденшелы удалённого пользователя должны быть стёрты"
        );
    }

    #[tokio::test]
    async fn register_rejects_offline_project() {
        let dir = LauncherDirGuard::acquire("auth_register_offline").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        seed_offline_project("OffProj").await;
        let state = offline_state("OffProj");

        let error = register_account(&state, "OffProj", "Steve", "password")
            .await
            .expect_err("регистрация на офлайн-профиле недоступна");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::OfflineProfile(reason)) if reason.contains("регистрация")
            ),
            "ожидается OfflineProfile: {error}"
        );
    }

    #[tokio::test]
    async fn delete_account_on_offline_project_skips_server_and_wipes_credentials() {
        let dir = LauncherDirGuard::acquire("auth_delete_offline").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        seed_offline_project("OffProj").await;
        storage::save_fallback("OffProj", "Steve", "refresh_token", "tok-off")
            .expect("сохранение токена");
        let state = state_with_session("Steve", "OffProj");

        delete_account_flow(&state, "OffProj", "Steve")
            .await
            .expect("удаление аккаунта без сервера");

        assert!(
            state.lock().await.session.is_none(),
            "сессия удалённого пользователя должна сбрасываться"
        );
        assert!(
            storage::get_credential("OffProj", "Steve", "refresh_token")
                .await
                .is_err(),
            "креденшелы должны быть стёрты без обращения к серверу"
        );
    }

    #[tokio::test]
    async fn delete_account_reports_wipe_failure() {
        let dir = LauncherDirGuard::acquire("auth_flow_delete_wipe_fail").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        std::fs::create_dir(dir.root().join("credentials.json"))
            .expect("заглушка недоступного хранилища");

        let state = state_with_session("Steve", "TestProj");

        let error = delete_account_flow(&state, "TestProj", "Steve")
            .await
            .expect_err("ошибка удаления креденшелов не должна проглатываться");

        assert!(
            error.to_string().contains("Не удалось удалить"),
            "неожиданная ошибка: {error}"
        );
        assert!(
            state.lock().await.session.is_some(),
            "при неудавшемся удалении сессия не сбрасывается"
        );
    }
}

mod restore_session_tests {
    use super::test_fixtures::seed_online_refresh_token;
    use super::{restore_and_persist_session, restore_session, wipe_project_credentials};
    use crate::auth::storage;
    use crate::test_support::{rotation_payload, LauncherDirGuard, MockEnv};
    use mockito::Matcher;
    use serde_json::json;

    async fn mock_rejected_refresh_with_rotation(
        server: &mut mockito::ServerGuard,
        project: &str,
        username: &str,
        rotated: &str,
    ) -> mockito::Mock {
        let project = project.to_string();
        let username = username.to_string();
        let rotated = rotated.to_string();
        server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-old"}).to_string(),
            ))
            .with_status(401)
            .with_chunked_body(move |writer| {
                storage::save_fallback(&project, &username, "refresh_token", &rotated)
                    .expect("запись ротированного токена");
                writer.write_all(b"{\"message\": \"invalid token\"}")?;
                Ok(())
            })
            .expect(1)
            .create_async()
            .await
    }

    #[tokio::test]
    async fn network_failure_keeps_refresh_token() {
        let _guard = LauncherDirGuard::acquire("restore_session_network").await;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("порт");
        let port = listener.local_addr().expect("адрес").port();
        drop(listener);

        seed_online_refresh_token(
            &format!("http://127.0.0.1:{port}"),
            "TestProj",
            "Steve",
            "tok-keep",
        )
        .await;

        let error = restore_session("TestProj", "Steve", None)
            .await
            .expect_err("сетевой сбой должен вернуть ошибку");

        assert!(
            !error.to_string().contains("Нет сохранённых учётных данных"),
            "сетевой сбой не должен подменяться на NoSavedCredentials: {error}"
        );
        assert_eq!(
            storage::get_credential("TestProj", "Steve", "refresh_token")
                .await
                .expect("токен должен остаться"),
            "tok-keep"
        );
    }

    #[tokio::test]
    async fn server_error_keeps_refresh_token() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_5xx").await;
        let mock = server
            .mock("POST", "/v1/common/auth/refresh")
            .with_status(503)
            .with_body("temporarily unavailable")
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), "TestProj", "Steve", "tok-keep").await;

        let error = restore_session("TestProj", "Steve", None)
            .await
            .expect_err("5xx должен вернуть ошибку");

        mock.assert_async().await;
        assert!(
            !error.to_string().contains("Нет сохранённых учётных данных"),
            "5xx не должен подменяться на NoSavedCredentials: {error}"
        );
        assert_eq!(
            storage::get_credential("TestProj", "Steve", "refresh_token")
                .await
                .expect("токен должен остаться"),
            "tok-keep"
        );
    }

    #[tokio::test]
    async fn forbidden_refresh_keeps_refresh_token() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_403").await;
        let rejected = server
            .mock("POST", "/v1/common/auth/refresh")
            .with_status(403)
            .with_body("{\"message\": \"blocked by waf\"}")
            .create_async()
            .await;
        let login = server
            .mock("POST", "/v1/common/auth/login")
            .expect(0)
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), "TestProj", "Steve", "tok-keep").await;

        let error = restore_session("TestProj", "Steve", Some("secret1"))
            .await
            .expect_err("403 от WAF/CDN должен вернуть ошибку");

        rejected.assert_async().await;
        login.assert_async().await;
        let message = format!("{error:#}");
        assert!(
            !message.contains("Нет сохранённых учётных данных"),
            "403 не должен подменяться на NoSavedCredentials: {message}"
        );
        assert!(
            message.contains("Не удалось обновить сессию"),
            "403 должен считаться временным сбоем, а не отклонением токена: {message}"
        );
        assert_eq!(
            storage::get_credential("TestProj", "Steve", "refresh_token")
                .await
                .expect("токен должен остаться на диске"),
            "tok-keep",
            "валидный refresh-токен не должен удаляться из-за 403"
        );
    }

    #[tokio::test]
    async fn rotated_token_transient_failure_keeps_refresh_token() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_rotated_transient").await;
        let project = "TestProj";
        let username = "steve";
        let rejected =
            mock_rejected_refresh_with_rotation(&mut server, project, username, "tok-rotated")
                .await;
        let transient = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-rotated"}).to_string(),
            ))
            .with_status(503)
            .with_body("temporarily unavailable")
            .expect(1)
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), project, username, "tok-old").await;

        let error = restore_session(project, username, None)
            .await
            .expect_err("временный сбой повторного refresh должен вернуть ошибку");

        rejected.assert_async().await;
        transient.assert_async().await;
        let message = format!("{error:#}");
        assert!(
            message.contains("Не удалось обновить сессию"),
            "ошибка должна говорить о сбое обновления: {message}"
        );
        assert_eq!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .expect("ротированный токен должен остаться"),
            "tok-rotated"
        );
    }

    #[tokio::test]
    async fn rotated_token_rejection_deletes_refresh_token_and_reports_no_saved_credentials() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_rotated_rejected").await;
        let project = "TestProj";
        let username = "steve";
        let rejected =
            mock_rejected_refresh_with_rotation(&mut server, project, username, "tok-rotated")
                .await;
        let rotated_rejected = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-rotated"}).to_string(),
            ))
            .with_status(401)
            .with_body("{\"message\": \"rotated token revoked\"}")
            .expect(1)
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), project, username, "tok-old").await;

        let error = restore_session(project, username, None)
            .await
            .expect_err("отклонённый ротированный токен без пароля должен давать ошибку");

        rejected.assert_async().await;
        rotated_rejected.assert_async().await;
        assert!(
            error.to_string().contains("Нет сохранённых учётных данных"),
            "ожидается NoSavedCredentials: {error}"
        );
        assert!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .is_err(),
            "отклонённый ротированный токен должен быть удалён"
        );
    }

    #[tokio::test]
    async fn unauthorized_deletes_refresh_token_and_reports_no_saved_credentials() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_401").await;
        let mock = server
            .mock("POST", "/v1/common/auth/refresh")
            .with_status(401)
            .with_body("{\"message\": \"invalid token\"}")
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), "TestProj", "Steve", "tok-dead").await;

        let error = restore_session("TestProj", "Steve", None)
            .await
            .expect_err("после отклонения токена и без пароля должна быть ошибка");

        mock.assert_async().await;
        assert!(
            error.to_string().contains("Нет сохранённых учётных данных"),
            "ожидается NoSavedCredentials: {error}"
        );
        assert!(
            storage::get_credential("TestProj", "Steve", "refresh_token")
                .await
                .is_err(),
            "отклонённый токен должен быть удалён"
        );
    }

    #[tokio::test]
    async fn unauthorized_falls_back_to_password_login() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_401_password").await;
        server
            .mock("POST", "/v1/common/auth/refresh")
            .with_status(401)
            .with_body("{\"message\": \"token revoked\"}")
            .create_async()
            .await;
        let login_mock = server
            .mock("POST", "/v1/common/auth/login")
            .with_status(200)
            .with_body(
                "{\"tokens\": {\"access_token\": \"access-1\", \"refresh_token\": \"refresh-1\"}, \
                 \"profile\": {\"uuid\": \"uuid-1\", \"username\": \"Steve\"}}",
            )
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), "TestProj", "Steve", "tok-dead").await;

        let data = restore_session("TestProj", "Steve", Some("secret"))
            .await
            .expect("вход по паролю должен пройти после отклонения токена");

        login_mock.assert_async().await;
        assert_eq!(data.tokens.access_token, "access-1");
        assert!(
            storage::get_credential("TestProj", "Steve", "refresh_token")
                .await
                .is_err(),
            "отклонённый токен должен быть удалён"
        );
    }

    #[tokio::test]
    async fn transient_read_failure_after_rejection_keeps_refresh_token() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_transient_read").await;
        let rejected = server
            .mock("POST", "/v1/common/auth/refresh")
            .with_status(401)
            .with_chunked_body(|writer| {
                storage::arm_transient_read_failure();
                writer.write_all(b"{\"message\": \"invalid token\"}")?;
                Ok(())
            })
            .expect(1)
            .create_async()
            .await;
        let recovered = server
            .mock("POST", "/v1/common/auth/refresh")
            .with_status(200)
            .with_body(rotation_payload("access-ok", "tok-ok"))
            .expect(1)
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), "TestProj", "Steve", "tok-keep").await;

        restore_session("TestProj", "Steve", None)
            .await
            .expect_err("при сбое чтения восстановление не должно завершаться успешно");

        assert_eq!(
            storage::get_credential("TestProj", "Steve", "refresh_token")
                .await
                .expect("транзиентный сбой чтения не должен стирать токен"),
            "tok-keep"
        );

        let data = restore_session("TestProj", "Steve", None)
            .await
            .expect("после проходящего сбоя сохранённый токен должен работать");
        assert_eq!(data.tokens.access_token, "access-ok");

        rejected.assert_async().await;
        recovered.assert_async().await;
    }

    #[tokio::test]
    async fn transient_read_failure_is_not_reported_as_missing_credentials() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_read_failure").await;
        server
            .mock("POST", "/v1/common/auth/refresh")
            .expect(0)
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), "TestProj", "Steve", "tok-keep").await;
        storage::arm_transient_read_failure();

        let error = restore_session("TestProj", "Steve", None)
            .await
            .expect_err("сбой чтения хранилища должен вернуть ошибку");

        let message = format!("{error:#}");
        assert!(
            !message.contains("Нет сохранённых учётных данных"),
            "сбой чтения не должен выдаваться за отсутствие токена: {message}"
        );
        assert!(
            message.contains("Не удалось прочитать сохранённые учётные данные"),
            "ошибка должна указывать на сбой хранилища: {message}"
        );
        assert_eq!(
            storage::get_credential("TestProj", "Steve", "refresh_token")
                .await
                .expect("токен должен остаться на диске"),
            "tok-keep"
        );
    }

    #[tokio::test]
    async fn transient_read_failure_falls_back_to_password_login() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_read_failure_password").await;
        let login = server
            .mock("POST", "/v1/common/auth/login")
            .with_status(200)
            .with_body(rotation_payload("access-login", "tok-login"))
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), "TestProj", "Steve", "tok-keep").await;
        storage::arm_transient_read_failure();

        let data = restore_session("TestProj", "Steve", Some("secret1"))
            .await
            .expect("при сбое чтения должен сработать вход по паролю");

        assert_eq!(data.tokens.access_token, "access-login");
        login.assert_async().await;
    }

    #[tokio::test]
    async fn username_case_difference_restores_and_persists_token() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_username_case").await;
        let refresh = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-case"}).to_string(),
            ))
            .with_status(200)
            .with_body(rotation_payload("access-case", "tok-case-2"))
            .expect(1)
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), "TestProj", "steve", "tok-case").await;

        restore_and_persist_session("TestProj", "Steve", None)
            .await
            .expect("канонизированный сервером ник не должен мешать восстановлению");

        refresh.assert_async().await;
        assert_eq!(
            storage::get_credential("TestProj", "STEVE", "refresh_token")
                .await
                .expect("ротированный токен должен сохраниться под нормализованным ключом"),
            "tok-case-2"
        );
    }

    #[tokio::test]
    async fn concurrent_rotations_keep_valid_refresh_token() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("restore_session_concurrent").await;
        let project = "RaceProj";
        let username = "Racer";

        let first_rotation = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-old"}).to_string(),
            ))
            .with_status(200)
            .with_body(rotation_payload("access-2", "tok-2"))
            .expect(1)
            .create_async()
            .await;
        let _rejected_old = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-old"}).to_string(),
            ))
            .with_status(401)
            .with_body("{\"message\": \"invalid token\"}")
            .create_async()
            .await;
        let second_rotation = server
            .mock("POST", "/v1/common/auth/refresh")
            .match_body(Matcher::PartialJsonString(
                json!({"refresh_token": "tok-2"}).to_string(),
            ))
            .with_status(200)
            .with_body(rotation_payload("access-3", "tok-3"))
            .expect(1)
            .create_async()
            .await;

        seed_online_refresh_token(&server.url(), project, username, "tok-old").await;

        let (first, second) = tokio::join!(
            restore_and_persist_session(project, username, None),
            restore_and_persist_session(project, username, None),
        );
        first.expect("первая ротация");
        second.expect("вторая ротация");

        let token = storage::get_credential(project, username, "refresh_token")
            .await
            .expect("валидный токен не должен удаляться параллельной ротацией");
        assert!(
            token == "tok-2" || token == "tok-3",
            "неожиданный токен: {token}"
        );
        first_rotation.assert_async().await;
        second_rotation.assert_async().await;

        wipe_project_credentials(project, &[username.to_string()])
            .await
            .expect("очистка хранилища после теста");
        assert!(
            storage::get_credential(project, username, "refresh_token")
                .await
                .is_err(),
            "тест должен убирать за собой записи хранилища"
        );
    }
}
