use super::{LauncherError, INTERNAL_ERROR_CODE};
use anyhow::anyhow;
use anyhow::Context as _;
use std::collections::HashSet;

fn code_groups() -> Vec<(LauncherError, &'static str)> {
    vec![
        (LauncherError::ProjectNotSelected, "project_not_selected"),
        (LauncherError::ProjectNameEmpty, "invalid_project_name"),
        (
            LauncherError::ProjectExists("x".to_string()),
            "project_exists",
        ),
        (
            LauncherError::ProjectProtected("x".to_string()),
            "project_protected",
        ),
        (
            LauncherError::ProjectGameRunning("x".to_string(), "y".to_string()),
            "project_game_running",
        ),
        (
            LauncherError::ProjectSettingsMismatch("a".to_string(), "b".to_string()),
            "project_settings_mismatch",
        ),
        (
            LauncherError::OfflineProfile("x".to_string()),
            "offline_profile",
        ),
        (LauncherError::NoSession, "auth_no_session"),
        (
            LauncherError::NoSavedCredentials("x".to_string()),
            "auth_no_saved_credentials",
        ),
        (LauncherError::ServerUrlMissing, "server_url_missing"),
        (LauncherError::UpdateServerMissing, "update_server_missing"),
        (
            LauncherError::UpdateVersionMissing("0".to_string()),
            "update_version_missing",
        ),
        (LauncherError::LoaderNotSelected, "loader_not_selected"),
        (
            LauncherError::HashMismatch("x".to_string()),
            "hash_mismatch",
        ),
        (LauncherError::SizeLimit("x".to_string()), "size_limit"),
        (
            LauncherError::InvalidModFilename("x".to_string()),
            "invalid_mod_filename",
        ),
        (LauncherError::ConfigCorrupt, "config_corrupt"),
        (LauncherError::DiskIo("x".to_string()), "disk_io"),
        (
            LauncherError::ManifestParse("x".to_string()),
            "manifest_parse",
        ),
        (LauncherError::Java("x".to_string()), "java"),
        (LauncherError::AuthServer("x".to_string()), "auth_server"),
        (
            LauncherError::LauncherServer("x".to_string()),
            "launcher_server",
        ),
        (
            LauncherError::GameDownload("x".to_string()),
            "game_download",
        ),
        (LauncherError::LoaderSetup("x".to_string()), "loader_setup"),
        (LauncherError::GameProcess("x".to_string()), "game_process"),
        (LauncherError::LaunchInProgress, "launch_in_progress"),
        (LauncherError::Update("x".to_string()), "update"),
        (LauncherError::Modrinth("x".to_string()), "modrinth"),
        (
            LauncherError::CredentialsStorage("x".to_string()),
            "auth_storage",
        ),
        (LauncherError::GameOptions("x".to_string()), "game_options"),
        (LauncherError::PlayerModel("x".to_string()), "player_model"),
        (
            LauncherError::FiguraAvatarExists("x".to_string()),
            "figura_avatar_exists",
        ),
        (LauncherError::Cancelled, "cancelled"),
        (LauncherError::Offline("x".to_string()), "offline"),
        (LauncherError::UsernameEmpty, "invalid_username"),
        (LauncherError::PasswordTooShort, "invalid_password"),
        (
            LauncherError::SessionMismatch("a".to_string(), "b".to_string()),
            "auth_session_mismatch",
        ),
        (LauncherError::Download("x".to_string()), "download"),
        (LauncherError::Http("x".to_string()), "http"),
        (
            LauncherError::HttpStatus {
                status: 404,
                message: "x".to_string(),
            },
            "http_status",
        ),
    ]
}

#[test]
fn codes_are_unique_across_catalog() {
    let codes = code_groups();
    let unique: HashSet<&str> = codes.iter().map(|(_, code)| *code).collect();
    assert_eq!(unique.len(), codes.len());
}

#[test]
fn codes_are_stable_per_variant_group() {
    for (variant, expected) in code_groups() {
        assert_eq!(variant.code(), expected);
    }
    for variant in [
        LauncherError::ProjectNameEmpty,
        LauncherError::ProjectNameTooLong,
        LauncherError::ProjectNameInvalidChars,
        LauncherError::ProjectNameReserved,
    ] {
        assert_eq!(variant.code(), "invalid_project_name");
    }
    assert_eq!(LauncherError::PasswordUnchanged.code(), "invalid_password");
}

#[test]
fn codes_differ_from_internal() {
    for (variant, _) in code_groups() {
        assert_ne!(variant.code(), INTERNAL_ERROR_CODE);
    }
}

#[test]
fn classify_keeps_existing_typed_error() {
    let original = anyhow!(LauncherError::NoSession);
    let wrapped = LauncherError::classify(
        Err::<(), _>(original).context("Не удалось запустить игру"),
        LauncherError::GameProcess,
    )
    .unwrap_err();
    let typed = wrapped
        .chain()
        .find_map(|cause| cause.downcast_ref::<LauncherError>());
    assert!(matches!(typed, Some(LauncherError::NoSession)));
}

#[test]
fn classify_wraps_untyped_error() {
    let wrapped = LauncherError::classify(
        Err::<(), _>(anyhow!("файл не найден")).context("Чтение конфига"),
        LauncherError::DiskIo,
    )
    .unwrap_err();
    let typed = wrapped
        .chain()
        .find_map(|cause| cause.downcast_ref::<LauncherError>());
    assert!(matches!(typed, Some(LauncherError::DiskIo(_))));
    assert_eq!(
        LauncherError::classify(
            Err::<(), _>(anyhow!("файл не найден")),
            LauncherError::DiskIo
        )
        .unwrap_err()
        .to_string(),
        "Ошибка файловой системы: файл не найден"
    );
}

#[test]
fn classify_overrides_generic_error() {
    let wrapped = LauncherError::classify(
        Err::<(), _>(anyhow!(LauncherError::Download(
            "поток оборвался".to_string()
        ))),
        LauncherError::Java,
    )
    .unwrap_err();
    let typed = wrapped
        .chain()
        .find_map(|cause| cause.downcast_ref::<LauncherError>());
    assert!(
        matches!(typed, Some(LauncherError::Java(_))),
        "обобщённая ошибка скачивания должна переопределяться доменной обёрткой"
    );
    assert_eq!(
        wrapped.to_string(),
        "Java: Не удалось скачать файл: поток оборвался"
    );

    let auth_wrapped = LauncherError::classify(
        Err::<(), _>(anyhow!(LauncherError::Http(
            "Неверный логин или пароль".to_string()
        ))),
        LauncherError::AuthServer,
    )
    .unwrap_err();
    assert_eq!(
        auth_wrapped.to_string(),
        "Сервер авторизации: Неверный логин или пароль"
    );
}

#[test]
fn in_chain_finds_nested_launcher_error() {
    let error = anyhow::Error::new(LauncherError::HttpStatus {
        status: 401,
        message: "token expired".to_string(),
    })
    .context("Не удалось обновить сессию");
    assert!(
        matches!(
            LauncherError::in_chain(&error),
            Some(LauncherError::HttpStatus { status: 401, .. })
        ),
        "ожидается HttpStatus в цепочке"
    );
}

#[test]
fn in_chain_returns_none_for_untyped_error() {
    let error = anyhow!("сбой сети").context("Чтение конфига");
    assert!(
        LauncherError::in_chain(&error).is_none(),
        "без LauncherError в цепочке хелпер возвращает None"
    );
}

#[test]
fn in_chain_keeps_typed_variant() {
    let error = anyhow::Error::new(LauncherError::NoSession).context("Не удалось запустить игру");
    assert!(matches!(
        LauncherError::in_chain(&error),
        Some(LauncherError::NoSession)
    ));
}

#[test]
fn has_status_matches_nested_http_status() {
    let error = anyhow::Error::new(LauncherError::HttpStatus {
        status: 401,
        message: "token expired".to_string(),
    })
    .context("Не удалось обновить сессию");
    assert!(LauncherError::has_status(&error, 401));
    assert!(!LauncherError::has_status(&error, 403));
    assert!(!LauncherError::has_status(&error, 500));
}

#[test]
fn has_status_ignores_other_error_kinds() {
    let untyped = anyhow!("сбой сети");
    assert!(!LauncherError::has_status(&untyped, 401));
    let typed = anyhow::Error::new(LauncherError::AuthServer("401".to_string()));
    assert!(!LauncherError::has_status(&typed, 401));
}

#[test]
fn is_unauthorized_checks_for_401_only() {
    let unauthorized = anyhow::Error::new(LauncherError::HttpStatus {
        status: 401,
        message: "token expired".to_string(),
    });
    assert!(LauncherError::is_unauthorized(&unauthorized));
    for status in [0, 403, 404, 500, u16::MAX] {
        let error = anyhow::Error::new(LauncherError::HttpStatus {
            status,
            message: "ошибка".to_string(),
        });
        assert!(
            !LauncherError::is_unauthorized(&error),
            "статус {status} не должен считаться неавторизованным"
        );
    }
}

#[test]
fn display_is_russian_user_facing_message() {
    assert_eq!(
        LauncherError::ProjectNotSelected.to_string(),
        "Проект не выбран"
    );
    assert_eq!(
        LauncherError::OfflineProfile("регистрация недоступна".to_string()).to_string(),
        "Одиночный профиль: регистрация недоступна"
    );
}
