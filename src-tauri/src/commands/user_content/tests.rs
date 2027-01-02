use super::*;

#[cfg(test)]
mod skin_size_tests {
    use super::{SKIN_FILE_READ, SKIN_MAX_BYTES};
    use crate::utils::errors::LauncherError;

    #[test]
    fn size_at_limit_is_accepted() {
        assert!(SKIN_FILE_READ.ensure_size(SKIN_MAX_BYTES).is_ok());
        assert!(SKIN_FILE_READ.ensure_size(0).is_ok());
    }

    #[test]
    fn size_above_limit_is_rejected() {
        let error = SKIN_FILE_READ
            .ensure_size(SKIN_MAX_BYTES + 1)
            .expect_err("превышение лимита");
        assert!(
            error.to_string().contains("слишком большой"),
            "ошибка должна объяснять превышение лимита: {error}"
        );
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::InvalidInput(_))
            ),
            "ожидается InvalidInput: {error}"
        );
    }
}

#[cfg(test)]
mod skin_cache_name_tests {
    use super::{digest_hex, skin_cache_name};
    use md5::{Digest, Md5};

    #[test]
    fn traversal_uuid_is_rejected() {
        let error = skin_cache_name("../../evil", "https://example.invalid/skin.png")
            .expect_err("uuid с обходом пути должен быть отклонён");
        assert!(
            error.to_string().contains("Некорректное значение uuid"),
            "ошибка должна объяснять проблему: {error}"
        );
    }

    #[test]
    fn windows_style_traversal_uuid_is_rejected() {
        assert!(skin_cache_name("..\\evil", "https://example.invalid/skin.png").is_err());
    }

    #[test]
    fn normal_uuid_builds_cache_name() {
        let url = "https://example.invalid/skin.png";
        let name =
            skin_cache_name("069a79f4-44e9-4726-a5be-fca90e38aaf5", url).expect("валидный uuid");
        let hash = Md5::digest(url.as_bytes());
        assert_eq!(
            name,
            format!(
                "069a79f4-44e9-4726-a5be-fca90e38aaf5_{}.png",
                digest_hex(hash)
            )
        );
    }
}

#[cfg(test)]
mod skin_origin_tests {
    use super::ensure_skin_origin;
    use crate::utils::errors::LauncherError;

    const SERVER: &str = "https://mc.example.com";

    #[test]
    fn same_origin_url_is_allowed() {
        ensure_skin_origin("https://mc.example.com/skins/1.png", Some(SERVER))
            .expect("совпадающий origin должен проходить");
        ensure_skin_origin("https://mc.example.com:443/skins/1.png", Some(SERVER))
            .expect("порт по умолчанию эквивалентен отсутствию порта");
    }

    #[test]
    fn foreign_host_is_rejected() {
        let error = ensure_skin_origin("https://evil.example/skins/1.png", Some(SERVER))
            .expect_err("чужой хост должен отклоняться");
        assert!(
            error.to_string().contains("только с сервера профиля"),
            "ошибка должна объяснять причину: {error}"
        );
    }

    #[test]
    fn localhost_ssrf_target_is_rejected() {
        for url in [
            "http://127.0.0.1:8080/admin",
            "http://localhost/metadata",
            "http://169.254.169.254/latest/meta-data",
        ] {
            assert!(
                ensure_skin_origin(url, Some(SERVER)).is_err(),
                "внутренний адрес не должен скачиваться: {url}"
            );
        }
    }

    #[test]
    fn different_port_and_scheme_are_rejected() {
        assert!(ensure_skin_origin("https://mc.example.com:8443/skin.png", Some(SERVER)).is_err());
        assert!(ensure_skin_origin("http://mc.example.com/skin.png", Some(SERVER)).is_err());
    }

    #[test]
    fn non_http_scheme_is_rejected() {
        for url in [
            "file:///etc/passwd",
            "ftp://mc.example.com/skin.png",
            "\\\\server\\share\\skin.png",
        ] {
            let error = ensure_skin_origin(url, Some(SERVER))
                .expect_err("не-http схема должна отклоняться: {url}");
            assert!(
                matches!(
                    error.downcast_ref::<LauncherError>(),
                    Some(LauncherError::InvalidInput(_))
                ),
                "ожидается InvalidInput для {url}: {error}"
            );
        }
    }

    #[test]
    fn unparseable_url_is_rejected() {
        assert!(ensure_skin_origin("not a url", Some(SERVER)).is_err());
    }

    #[test]
    fn missing_server_url_is_rejected() {
        let error = ensure_skin_origin("https://mc.example.com/skins/1.png", None)
            .expect_err("без адреса сервера скачивание запрещено");
        assert!(
            error.to_string().contains("только с сервера профиля"),
            "ошибка должна объяснять причину: {error}"
        );
    }
}

#[cfg(test)]
mod profile_skin_tests {
    use super::{get_profile_skin_inner, skin_cache_name, SKIN_MAX_BYTES};
    use crate::state::dto::GlobalState;
    use crate::test_support::{online_global_state, MockEnv};
    use crate::utils::errors::LauncherError;
    use tokio::sync::Mutex;

    fn online_state(server_url: &str, with_session: bool) -> Mutex<GlobalState> {
        online_global_state("Cordelia", "Steve", server_url, with_session)
    }

    #[tokio::test]
    async fn profile_skin_downloads_then_serves_from_cache() {
        let mut env = MockEnv::acquire("profile_skin_flow").await;
        let url = format!("{}/skins/1.png", env.server.url());
        let state = online_state(&env.server.url(), true);

        let fresh = env
            .server
            .mock("GET", "/skins/1.png")
            .with_status(200)
            .with_body("fresh bytes")
            .expect(1)
            .create_async()
            .await;

        let bytes = get_profile_skin_inner(&state, &url)
            .await
            .expect("первое получение скачивает скин");
        assert_eq!(bytes, b"fresh bytes");
        fresh.assert_async().await;

        let cache_dir = env.dir.project_dir("Cordelia").join("profile_skins");
        let cache_file = cache_dir.join(skin_cache_name("uuid-1", &url).expect("имя кэша"));
        assert_eq!(
            std::fs::read(&cache_file).expect("кэш-файл"),
            b"fresh bytes",
            "скин должен кэшироваться"
        );

        let stale = env
            .server
            .mock("GET", "/skins/1.png")
            .with_status(200)
            .with_body("newer bytes")
            .expect(0)
            .create_async()
            .await;

        let bytes = get_profile_skin_inner(&state, &url)
            .await
            .expect("повторное получение берёт скин из кэша");
        assert_eq!(
            bytes, b"fresh bytes",
            "кэш должен иметь приоритет над сервером"
        );
        stale.assert_async().await;
    }

    #[tokio::test]
    async fn profile_skin_cleans_stale_cache_entries_for_the_uuid() {
        let mut env = MockEnv::acquire("profile_skin_cleanup").await;
        let url = format!("{}/skins/1.png", env.server.url());
        let state = online_state(&env.server.url(), true);
        env.server
            .mock("GET", "/skins/1.png")
            .with_status(200)
            .with_body("bytes")
            .create_async()
            .await;

        let cache_dir = env.dir.project_dir("Cordelia").join("profile_skins");
        std::fs::create_dir_all(&cache_dir).expect("создание каталога кэша");
        std::fs::write(cache_dir.join("uuid-1_old.png"), b"stale").expect("запись старого кэша");
        std::fs::write(cache_dir.join("uuid-2_keep.png"), b"other").expect("запись чужого кэша");

        get_profile_skin_inner(&state, &url)
            .await
            .expect("получение скина");

        assert!(
            !cache_dir.join("uuid-1_old.png").exists(),
            "старый кэш того же uuid должен удаляться"
        );
        assert!(
            cache_dir.join("uuid-2_keep.png").exists(),
            "кэш другого uuid не должен трогаться"
        );
    }

    #[tokio::test]
    async fn profile_skin_requires_session() {
        let env = MockEnv::acquire("profile_skin_no_session").await;
        let url = format!("{}/skins/1.png", env.server.url());
        let state = online_state(&env.server.url(), false);

        let error = get_profile_skin_inner(&state, &url)
            .await
            .expect_err("без сессии получение скина невозможно");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::NoSession)
            ),
            "ожидается NoSession: {error:#}"
        );
    }

    #[tokio::test]
    async fn profile_skin_rejects_foreign_origin_url() {
        let env = MockEnv::acquire("profile_skin_foreign").await;
        let state = online_state(&env.server.url(), true);

        let error = get_profile_skin_inner(&state, "https://evil.example/skins/1.png")
            .await
            .expect_err("чужой origin должен отклоняться");

        assert!(
            error.to_string().contains("только с сервера профиля"),
            "ошибка должна объяснять причину: {error}"
        );
    }

    #[tokio::test]
    async fn oversized_skin_download_fails_without_cache() {
        let mut env = MockEnv::acquire("skin_download_oversize").await;
        let body = vec![0x89u8; SKIN_MAX_BYTES as usize + 1];
        env.server
            .mock("GET", "/skins/a.png")
            .with_status(200)
            .with_body(body)
            .create_async()
            .await;

        let url = format!("{}/skins/a.png", env.server.url());
        let error = get_profile_skin_inner(&online_state(&env.server.url(), true), &url)
            .await
            .expect_err("скин сверх лимита должен отклоняться");

        assert!(
            error.chain().any(|cause| matches!(
                cause.downcast_ref::<LauncherError>(),
                Some(LauncherError::SizeLimit(_))
            )),
            "ожидался SizeLimit: {error}"
        );
        let cache_dir = env.dir.project_dir("Cordelia").join("profile_skins");
        assert!(
            std::fs::read_dir(&cache_dir)
                .map(|mut entries| entries.next().is_none())
                .unwrap_or(true),
            "перекачанный сверх лимита скин не должен попадать в кэш"
        );
    }
}

#[cfg(test)]
mod read_guard_tests {
    use super::read_skin_file;
    use crate::test_support::TempDir;

    #[tokio::test]
    async fn read_skin_file_rejects_unapproved_path() {
        let dir = TempDir::new("read_skin_unapproved");
        let path = dir.0.join("skin.png");
        std::fs::write(&path, b"png").expect("файл-заглушка");

        let error = read_skin_file(path.to_string_lossy().into_owned())
            .await
            .err()
            .expect("путь вне разрешённых каталогов должен отклоняться");

        assert_eq!(
            error.code, "invalid_input",
            "ожидается InvalidInput: {error:?}"
        );
    }
}

#[cfg(test)]
mod offline_skin_tests {
    use super::{parse_save_offline_skin_request, save_offline_skin_inner, SKIN_MAX_BYTES};
    use crate::test_support::LauncherDirGuard;
    use crate::utils::errors::LauncherError;

    fn offline_skin_headers(project: &str, model: &str) -> tauri::http::HeaderMap {
        let mut headers = tauri::http::HeaderMap::new();
        headers.insert(
            "Project-Name",
            tauri::http::HeaderValue::from_str(project).expect("заголовок проекта"),
        );
        headers.insert(
            "Skin-Model",
            tauri::http::HeaderValue::from_str(model).expect("заголовок модели"),
        );
        headers
    }

    #[test]
    fn parse_save_offline_skin_request_reads_headers_and_raw_body() {
        let headers = offline_skin_headers("%D0%90%D0%BB%D1%8C%D1%84%D0%B0", "slim");
        let body = tauri::ipc::InvokeBody::Raw(vec![137, 80, 78, 71]);

        let (project_name, model, file_data) =
            parse_save_offline_skin_request(&headers, &body).expect("разбор raw-body запроса");

        assert_eq!(project_name, "Альфа");
        assert_eq!(model, "slim");
        assert_eq!(file_data, vec![137, 80, 78, 71]);
    }

    #[test]
    fn parse_save_offline_skin_request_rejects_json_body() {
        let headers = offline_skin_headers("Alpha", "classic");
        let body = tauri::ipc::InvokeBody::Json(serde_json::json!({
            "projectName": "Alpha",
            "model": "classic",
            "fileData": [1, 2, 3]
        }));

        let error = parse_save_offline_skin_request(&headers, &body)
            .expect_err("JSON-тело должно отклоняться");

        assert!(
            error.to_string().contains("бинарным телом"),
            "ошибка: {error}"
        );
        assert!(matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ));
    }

    #[test]
    fn parse_save_offline_skin_request_requires_project_and_model_headers() {
        let body = tauri::ipc::InvokeBody::Raw(vec![1]);

        let mut without_project = offline_skin_headers("Alpha", "slim");
        without_project.remove("Project-Name");
        let error = parse_save_offline_skin_request(&without_project, &body)
            .expect_err("Project-Name обязателен");
        assert!(
            error.to_string().contains("Project-Name"),
            "ошибка: {error}"
        );

        let mut without_model = offline_skin_headers("Alpha", "slim");
        without_model.remove("Skin-Model");
        let error = parse_save_offline_skin_request(&without_model, &body)
            .expect_err("Skin-Model обязателен");
        assert!(error.to_string().contains("Skin-Model"), "ошибка: {error}");
    }

    #[tokio::test]
    async fn save_offline_skin_writes_into_the_named_project_dir() {
        let guard = LauncherDirGuard::acquire("offline_skin_named").await;

        save_offline_skin_inner("Alpha", "slim", vec![1, 2, 3])
            .await
            .expect("сохранение скина в именованный проект");

        let dir = guard.project_dir("Alpha").join("profile_skins");
        assert!(dir.join("offline_skin.png").exists(), "png на месте");
        assert!(
            dir.join("offline_skin.json").exists(),
            "метаданные на месте"
        );
        assert!(
            !guard.project_dir("Beta").exists(),
            "чужой проект не должен создаваться"
        );
    }

    #[tokio::test]
    async fn save_offline_skin_rejects_path_like_project_name() {
        let _guard = LauncherDirGuard::acquire("offline_skin_invalid_name").await;

        let error = save_offline_skin_inner("../Evil", "slim", vec![1])
            .await
            .expect_err("путь в имени проекта должен отклоняться");

        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::ProjectNameInvalidChars)
            ),
            "ожидается ProjectNameInvalidChars: {error:#}"
        );
    }

    fn assert_invalid_input_no_dir(guard: &LauncherDirGuard, error: anyhow::Error, project: &str) {
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::InvalidInput(_))
            ),
            "ожидается InvalidInput: {error:#}"
        );
        assert!(
            !guard.project_dir(project).exists(),
            "файлов быть не должно"
        );
    }

    #[tokio::test]
    async fn save_offline_skin_rejects_unknown_model() {
        let guard = LauncherDirGuard::acquire("offline_skin_invalid_model").await;

        let error = save_offline_skin_inner("Alpha", "hd", vec![1])
            .await
            .expect_err("неизвестная модель должна отклоняться");

        assert_invalid_input_no_dir(&guard, error, "Alpha");
    }

    #[tokio::test]
    async fn save_offline_skin_rejects_oversized_file() {
        let guard = LauncherDirGuard::acquire("offline_skin_oversize").await;

        let error =
            save_offline_skin_inner("Alpha", "slim", vec![0u8; SKIN_MAX_BYTES as usize + 1])
                .await
                .expect_err("превышение лимита должно отклоняться");

        assert_invalid_input_no_dir(&guard, error, "Alpha");
    }
}
