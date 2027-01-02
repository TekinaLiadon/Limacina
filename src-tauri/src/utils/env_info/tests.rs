use super::{
    available_cpu_cores, canonicalize_parent_path, ensure_https_url, ensure_safe_project_name,
    ensure_safe_relative_path, exe_dir, get_launcher_name, is_safe_relative_path,
    is_valid_folder_name, launcher_path, normalize_launcher_name, normalize_server_url,
    path_from_mixed_separators, project_dir, unix_now_secs,
};
use crate::test_support::EnvVarGuard;
use crate::utils::errors::LauncherError;

#[test]
fn launcher_name_is_normalized_to_capitalized_form() {
    assert_eq!(normalize_launcher_name("limacina"), "Limacina");
    assert_eq!(normalize_launcher_name("LIMACINA"), "Limacina");
    assert_eq!(normalize_launcher_name("LiMaCiNa"), "Limacina");
    assert_eq!(normalize_launcher_name("лимацина"), "Лимацина");
    assert_eq!(
        normalize_launcher_name(" Limacina "),
        " limacina ",
        "первый символ любой, хвост приводится к нижнему регистру"
    );
    assert_eq!(normalize_launcher_name(""), "");
}

#[test]
fn get_launcher_name_treats_blank_env_as_missing() {
    {
        let _guard = EnvVarGuard::acquire("LAUNCHER_NAME", Some(""));
        assert_eq!(get_launcher_name(), "Limacina");
    }

    {
        let _guard = EnvVarGuard::acquire("LAUNCHER_NAME", Some("   "));
        assert_eq!(get_launcher_name(), "Limacina");
    }
}

#[test]
fn get_launcher_name_falls_back_to_env_or_default() {
    let _guard = EnvVarGuard::lock("LAUNCHER_NAME");
    let expected = std::env::var("LAUNCHER_NAME")
        .ok()
        .filter(|raw| !raw.trim().is_empty())
        .map(|raw| normalize_launcher_name(&raw))
        .unwrap_or_else(|| "Limacina".to_string());
    assert_eq!(get_launcher_name(), expected);
}

#[test]
fn available_cpu_cores_is_positive() {
    let cores = available_cpu_cores().expect("число ядер хоста");
    assert!(cores >= 1, "число ядер должно быть положительным: {cores}");
}

#[test]
fn ensure_safe_relative_path_rejects_traversal_and_accepts_plain() {
    let error = ensure_safe_relative_path("../evil", "версии игры")
        .expect_err("обход пути должен быть отклонён");
    assert!(
        error
            .to_string()
            .contains("Некорректное значение версии игры"),
        "ошибка должна называть проверяемое значение: {error}"
    );
    assert!(ensure_safe_relative_path("..\\evil", "версия игры").is_err());
    assert!(ensure_safe_relative_path("1.20.1", "версии игры").is_ok());
}

#[test]
fn normalize_adds_scheme_and_strips_trailing_slash() {
    assert_eq!(
        normalize_server_url("mc.example.com"),
        "https://mc.example.com"
    );
    assert_eq!(
        normalize_server_url("mc.example.com:3000/"),
        "https://mc.example.com:3000"
    );
    assert_eq!(
        normalize_server_url("  192.168.0.10:8080  "),
        "https://192.168.0.10:8080"
    );
}

#[test]
fn normalize_keeps_explicit_scheme() {
    assert_eq!(
        normalize_server_url("https://mc.example.com/"),
        "https://mc.example.com"
    );
    assert_eq!(
        normalize_server_url("http://mc.example.com"),
        "http://mc.example.com"
    );
}

#[test]
fn safe_relative_path_accepts_nested_files() {
    assert!(is_safe_relative_path("mods/industrial.jar"));
    assert!(is_safe_relative_path("config/settings.json"));
    assert!(is_safe_relative_path("authlib-injector.jar"));
}

#[test]
fn safe_relative_path_rejects_traversal() {
    assert!(!is_safe_relative_path("../escape.json"));
    assert!(!is_safe_relative_path("mods/../../escape.jar"));
    assert!(!is_safe_relative_path("/absolute/path.jar"));
    assert!(!is_safe_relative_path("C:/windows/evil.dll"));
    assert!(!is_safe_relative_path(r"mods\..\..\evil.jar"));
}

#[test]
fn parent_path_rejects_empty_input() {
    let error = canonicalize_parent_path("   ").expect_err("пустой путь должен отклоняться");
    assert!(
        error.to_string().contains("Не указана папка"),
        "ошибка должна объяснять причину: {error}"
    );
}

#[test]
fn parent_path_rejects_relative_input() {
    let error = canonicalize_parent_path("Games/Limacina")
        .expect_err("относительный путь должен отклоняться");
    assert!(
        error.to_string().contains("должен быть абсолютным"),
        "ошибка должна объяснять причину: {error}"
    );
}

#[test]
fn parent_path_rejects_parent_dir_components() {
    for raw in [
        "/tmp/limacina_test/../etc",
        "/tmp/limacina_test/sub/../../../root",
        "/../etc",
    ] {
        let error = canonicalize_parent_path(raw).expect_err("обход «..» должен отклоняться");
        assert!(
            error.to_string().contains("\"..\""),
            "ошибка должна называть проблему для {raw}: {error}"
        );
    }
}

#[test]
fn parent_path_keeps_missing_tail_without_creating_it() {
    let base = std::env::temp_dir();
    let target = base.join("limacina_parent_missing_tail");

    let canonical =
        canonicalize_parent_path(&target.to_string_lossy()).expect("несуществующий хвост допустим");

    assert_eq!(canonical, target);
    assert!(!target.exists(), "папка не должна создаваться при проверке");
}

#[cfg(unix)]
#[test]
fn parent_path_resolves_symlink_prefix() {
    let dir = crate::test_support::TempDir::new("parent_symlink");
    let link = std::env::temp_dir().join(format!(
        "limacina_parent_link_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos()
    ));
    std::os::unix::fs::symlink(&dir.0, &link).expect("символическая ссылка");

    let canonical = canonicalize_parent_path(&link.to_string_lossy())
        .expect("ссылка должна разворачиваться в реальный путь");

    let _ = std::fs::remove_file(&link);
    assert_eq!(canonical, dir.0, "симлинк резолвится в целевой каталог");
}

#[test]
fn parent_path_normalizes_forward_slashes() {
    if cfg!(windows) {
        assert_eq!(
            canonicalize_parent_path("C:/Games").expect("смешанные разделители"),
            std::path::PathBuf::from("C:\\Games")
        );
    } else {
        let base = std::env::temp_dir();
        assert_eq!(
            canonicalize_parent_path(base.join("x/y").to_string_lossy().as_ref())
                .expect("смешанные разделители"),
            base.join("x/y")
        );
    }
}

#[test]
fn path_from_mixed_separators_uses_platform_separator() {
    let expected: std::path::PathBuf = ["a", "b", "c"].iter().collect();
    assert_eq!(path_from_mixed_separators("a/b/c"), expected);
    assert_eq!(
        path_from_mixed_separators("C:/Games/limacina"),
        std::path::PathBuf::from(format!(
            "C:{sep}Games{sep}limacina",
            sep = std::path::MAIN_SEPARATOR
        ))
    );
    assert_eq!(path_from_mixed_separators(""), std::path::PathBuf::new());
}

#[test]
fn ensure_safe_project_name_rejects_traversal_and_accepts_plain() {
    let error = ensure_safe_project_name("../evil").expect_err("обход пути должен быть отклонён");
    assert!(
        error
            .to_string()
            .contains("Некорректное имя проекта: ../evil"),
        "ошибка должна называть имя проекта: {error}"
    );
    assert!(ensure_safe_project_name("..\\evil").is_err());
    assert!(ensure_safe_project_name("Cordelia").is_ok());
}

#[test]
fn is_valid_folder_name_enforces_folder_rules() {
    assert!(is_valid_folder_name("Cordelia"));
    assert!(is_valid_folder_name("Геката"));
    assert!(is_valid_folder_name("a.b"));
    assert!(is_valid_folder_name(&"a".repeat(64)));
    assert!(!is_valid_folder_name(""));
    assert!(!is_valid_folder_name("."));
    assert!(!is_valid_folder_name(".."));
    assert!(!is_valid_folder_name("../secret"));
    assert!(!is_valid_folder_name("nested/avatar"));
    assert!(!is_valid_folder_name(r"nested\avatar"));
    assert!(!is_valid_folder_name("a:b"));
    assert!(!is_valid_folder_name(&"a".repeat(65)));
}

#[test]
fn unix_now_secs_returns_current_epoch() {
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("системное время")
        .as_secs();
    let now = unix_now_secs();
    let after = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("системное время")
        .as_secs();
    assert!(
        before <= now && now <= after,
        "время должно лежать между замерами: {before} <= {now} <= {after}"
    );
}

#[test]
fn exe_dir_returns_current_executable_parent() {
    let expected = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()));
    let dir = exe_dir().expect("папка исполняемого файла");
    assert_eq!(Some(dir), expected);
    assert!(exe_dir().expect("папка исполняемого файла").is_dir());
}

#[test]
fn ensure_https_url_parses_and_requires_https() {
    let check = |url: &str| {
        ensure_https_url(
            url,
            |_, error| anyhow::anyhow!("разбор: {error}"),
            |url| anyhow::anyhow!("схема: {url}"),
        )
    };
    assert!(check("https://example.com/a").is_ok());
    assert_eq!(
        check("http://example.com/a")
            .expect_err("http должен отклоняться")
            .to_string(),
        "схема: http://example.com/a"
    );
    assert_eq!(
        check("ftp://example.com/a").expect_err("ftp").to_string(),
        "схема: ftp://example.com/a"
    );
    let error = check("not a url").expect_err("битый URL должен отклоняться");
    assert!(
        error.to_string().starts_with("разбор: "),
        "ошибка разбора пробрасывается форматтеру: {error}"
    );
}

#[test]
fn project_dir_appends_project_segment_with_error_wrapper() {
    let expected = launcher_path(Some("Cordelia")).expect("базовый путь");
    assert_eq!(
        project_dir("Cordelia", LauncherError::GameDownload).expect("папка проекта"),
        expected
    );
    assert_eq!(
        project_dir("Cordelia", LauncherError::LoaderSetup).expect("папка проекта"),
        expected
    );
    assert_eq!(
        expected.file_name().and_then(|n| n.to_str()),
        Some("Cordelia")
    );
}
