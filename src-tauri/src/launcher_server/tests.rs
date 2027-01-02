use super::*;

mod session_retry_tests {
    use super::with_session_retry;
    use crate::auth::storage;
    use crate::auth::OFFLINE_ACCESS_TOKEN;
    use crate::commands::auth::wipe_project_credentials;
    use crate::state::dto::{GlobalState, ProjectConfig, SessionTokens};
    use crate::state::launcher_config::LauncherConfig;
    use crate::test_support::{
        rotation_payload, seed_offline_project, seed_online_project, LauncherDirGuard, MockEnv,
    };
    use crate::utils::errors::LauncherError;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::Mutex;

    fn state(project_name: &str, online: bool, access_token: &str) -> Mutex<GlobalState> {
        Mutex::new(GlobalState {
            project_config: ProjectConfig {
                project_name: project_name.to_string(),
                online,
                ..ProjectConfig::default()
            },
            session: Some(SessionTokens {
                access_token: access_token.to_string(),
                uuid: "uuid-1".to_string(),
                username: "Steve".to_string(),
                project_name: project_name.to_string(),
            }),
            launcher_config: Some(LauncherConfig::default()),
            app_version: String::new(),
        })
    }

    fn unauthorized() -> anyhow::Error {
        LauncherError::HttpStatus {
            status: 401,
            message: "token expired".to_string(),
        }
        .into()
    }

    #[tokio::test]
    async fn offline_token_unauthorized_fails_with_offline_profile_without_retry() {
        let _guard = LauncherDirGuard::acquire("session_retry_offline_token").await;
        seed_offline_project("OffProj").await;
        let state = state("OffProj", false, OFFLINE_ACCESS_TOKEN);
        let attempts = AtomicUsize::new(0);

        let error = with_session_retry(&state, || async {
            attempts.fetch_add(1, Ordering::SeqCst);
            Err::<u8, _>(unauthorized())
        })
        .await
        .expect_err("офлайн-токен не должен восстанавливаться через сервер");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::OfflineProfile(_))
            ),
            "ожидается OfflineProfile: {error}"
        );
        assert_eq!(
            attempts.load(Ordering::SeqCst),
            1,
            "повторный запрос для офлайн-токена не должен выполняться"
        );
    }

    #[tokio::test]
    async fn unauthorized_online_session_restores_and_retries_request() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("session_retry_online").await;
        let refresh = server
            .mock("POST", "/v1/common/auth/refresh")
            .with_status(200)
            .with_body(rotation_payload("access-2", "tok-2"))
            .create_async()
            .await;

        seed_online_project("TestProj", &server.url()).await;
        storage::save_fallback("TestProj", "Steve", "refresh_token", "tok-1")
            .expect("сохранение токена");
        let state = state("TestProj", true, "access-1");
        let attempts = AtomicUsize::new(0);

        let result = with_session_retry(&state, || async {
            if attempts.fetch_add(1, Ordering::SeqCst) == 0 {
                Err(unauthorized())
            } else {
                Ok("done")
            }
        })
        .await
        .expect("ретрай после восстановления сессии");

        refresh.assert_async().await;
        assert_eq!(result, "done");
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert_eq!(
            state
                .lock()
                .await
                .session
                .as_ref()
                .expect("сессия")
                .access_token,
            "access-2",
            "токен сессии должен обновиться после restore"
        );

        wipe_project_credentials("TestProj", &["Steve".to_string()])
            .await
            .expect("очистка хранилища после теста");
    }
}

mod launcher_session_tests {
    use super::with_launcher_session;
    use crate::state::dto::GlobalState;
    use crate::utils::errors::LauncherError;
    use tokio::sync::Mutex;

    #[tokio::test]
    async fn wraps_untyped_error_as_launcher_server() {
        let state = Mutex::new(GlobalState::default());
        let error = with_launcher_session(&state, || async {
            Err::<u8, _>(anyhow::anyhow!("сбои сети"))
        })
        .await
        .expect_err("ошибка должна вернуться");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::LauncherServer(_))
            ),
            "ожидается LauncherServer: {error:#}"
        );
        assert!(error.to_string().contains("сбои сети"));
    }

    #[tokio::test]
    async fn wraps_http_status_as_launcher_server() {
        let state = Mutex::new(GlobalState::default());
        let error = with_launcher_session(&state, || async {
            Err::<(), _>(
                LauncherError::HttpStatus {
                    status: 503,
                    message: "техработы".to_string(),
                }
                .into(),
            )
        })
        .await
        .expect_err("ошибка статуса должна вернуться");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::LauncherServer(_))
            ),
            "ожидается LauncherServer: {error:#}"
        );
        assert!(error.to_string().contains("техработы"));
    }

    #[tokio::test]
    async fn preserves_typed_non_generic_error() {
        let state = Mutex::new(GlobalState::default());
        let error = with_launcher_session(&state, || async {
            Err::<(), _>(LauncherError::InvalidInput("некорректный uuid".to_string()).into())
        })
        .await
        .expect_err("ошибка должна вернуться");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::InvalidInput(_))
            ),
            "типизированная ошибка не должна подменяться: {error:#}"
        );
    }
}

mod fetch_project_config_tests {
    use super::fetch_project_config;
    use crate::test_support::{launcher_config_body, mock_get};
    use crate::utils::errors::LauncherError;
    use crate::utils::install_id::LAUNCHER_ID_HEADER;
    use mockito::Server;

    fn launcher_server_error(error: &anyhow::Error) -> Option<&LauncherError> {
        error
            .chain()
            .find_map(|cause| cause.downcast_ref::<LauncherError>())
            .and_then(|e| match e {
                LauncherError::LauncherServer(_) => Some(e),
                _ => None,
            })
    }

    #[tokio::test]
    async fn parses_server_config_with_launcher_id_header() {
        crate::utils::install_id::override_install_id_for_tests("test-install-id");
        let mut server = Server::new_async().await;
        let body = launcher_config_body("TestProj", "vanilla", None, None, None);
        server
            .mock("GET", "/v1/launcher/config")
            .match_header(LAUNCHER_ID_HEADER, mockito::Matcher::Any)
            .with_status(200)
            .with_body(body)
            .create_async()
            .await;

        let config = fetch_project_config(&server.url())
            .await
            .expect("валидный конфиг должен разбираться");

        assert_eq!(config.project_name, "TestProj");
        assert_eq!(config.mc_version, "1.20.1");
        assert_eq!(config.min_memory, "-Xms512M");
        assert_eq!(config.sync_folders, vec!["mods".to_string()]);
        assert!(config.additive_folders.is_empty());
    }

    #[tokio::test]
    async fn parses_server_sync_folders_and_keeps_explicit_empty_list() {
        let mut server = Server::new_async().await;
        let body = launcher_config_body(
            "TestProj",
            "fabric",
            None,
            Some(&["mods", "configs"]),
            Some(&["configs", "resourcepacks"]),
        );
        mock_get(&mut server, "/v1/launcher/config", 200, &body).await;
        let config = fetch_project_config(&server.url())
            .await
            .expect("syncFolders из конфига сервера");
        assert_eq!(
            config.sync_folders,
            vec!["mods".to_string(), "configs".to_string()]
        );
        assert_eq!(
            config.additive_folders,
            vec!["configs".to_string(), "resourcepacks".to_string()]
        );
        assert_eq!(
            config.normalized_additive_folders(),
            vec!["resourcepacks".to_string()],
            "папка из syncFolders исключается из additiveFolders"
        );

        let mut empty_server = Server::new_async().await;
        let empty_body = launcher_config_body("TestProj", "fabric", None, Some(&[]), None);
        mock_get(&mut empty_server, "/v1/launcher/config", 200, &empty_body).await;
        let empty = fetch_project_config(&empty_server.url())
            .await
            .expect("пустой syncFolders");
        assert!(empty.sync_folders.is_empty());
        assert!(empty.additive_folders.is_empty());
    }

    #[tokio::test]
    async fn http_error_is_classified_with_status_in_message() {
        let mut server = Server::new_async().await;
        mock_get(&mut server, "/v1/launcher/config", 503, "maintenance").await;

        let error = fetch_project_config(&server.url())
            .await
            .expect_err("ошибка сервера должна пробрасываться");

        assert!(
            launcher_server_error(&error).is_some(),
            "ожидается LauncherServer: {error:#}"
        );
        assert!(
            error.to_string().contains("503"),
            "сообщение должно называть статус: {error:#}"
        );
    }

    #[tokio::test]
    async fn unparseable_body_is_classified_as_launcher_server() {
        let mut server = Server::new_async().await;
        mock_get(
            &mut server,
            "/v1/launcher/config",
            200,
            "<html>not json</html>",
        )
        .await;

        let error = fetch_project_config(&server.url())
            .await
            .expect_err("мусор вместо JSON должен отклоняться");

        assert!(
            launcher_server_error(&error).is_some(),
            "ожидается LauncherServer: {error:#}"
        );
    }

    #[tokio::test]
    async fn missing_project_name_is_rejected() {
        let mut server = Server::new_async().await;
        let body = launcher_config_body("", "vanilla", None, None, None);
        mock_get(&mut server, "/v1/launcher/config", 200, &body).await;

        let error = fetch_project_config(&server.url())
            .await
            .expect_err("конфиг без названия проекта должен отклоняться");

        assert!(
            error.to_string().contains("не вернул название проекта"),
            "сообщение должно объяснять причину: {error:#}"
        );
        assert!(
            launcher_server_error(&error).is_some(),
            "ожидается LauncherServer: {error:#}"
        );
    }
}
