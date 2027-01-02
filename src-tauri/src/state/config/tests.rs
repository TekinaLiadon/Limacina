use super::{
    config_file_path, current_project_config, load_config, load_config_or_default,
    seed_broken_project_config, update_project_config, validate_project_name,
};
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::test_support::{part_files_in, seeded_global_state, LauncherDirGuard};
use crate::utils::errors::LauncherError;
use tokio::sync::Mutex;

#[test]
fn ensure_project_selected_rejects_blank_names() {
    for name in ["", "   ", "\t"] {
        assert!(
            super::ensure_project_selected(name).is_err(),
            "имя {name:?} должно отклоняться"
        );
    }
    assert!(super::ensure_project_selected("Limacina").is_ok());
}

#[tokio::test]
async fn current_project_config_requires_selected_project() {
    let state = Mutex::new(GlobalState::default());

    let error = current_project_config(&state)
        .await
        .expect_err("пустой проект должен отклоняться");
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::ProjectNotSelected)
        ),
        "ожидается ProjectNotSelected: {error}"
    );
}

#[tokio::test]
async fn current_project_config_returns_clone_of_active_config() {
    let state = Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: "Current".to_string(),
            mc_version: "1.20.1".to_string(),
            ..ProjectConfig::default()
        },
        ..GlobalState::default()
    });

    let config = current_project_config(&state)
        .await
        .expect("выбранный проект должен возвращаться");

    assert_eq!(config.project_name, "Current");
    assert_eq!(config.mc_version, "1.20.1");
}

#[test]
fn validate_accepts_normal_names() {
    for name in ["Limacina", "мой сервер", "Test_1", "  Cordelia  "] {
        validate_project_name(name).expect("имя должно проходить валидацию");
    }
}

#[test]
fn validate_rejects_empty_too_long_and_reserved() {
    assert!(validate_project_name("   ").is_err());
    assert!(validate_project_name(&"a".repeat(65)).is_err());
    assert!(validate_project_name("Config").is_err());
}

#[test]
fn validate_rejects_traversal_and_absolute_paths() {
    for name in [
        "../evil",
        "..\\evil",
        "a/../b",
        "/absolute",
        "C:\\windows",
        "C:/windows",
        "a/b",
        "a.b",
    ] {
        assert!(
            validate_project_name(name).is_err(),
            "имя {name:?} должно отклоняться"
        );
    }
}

#[test]
fn config_file_path_rejects_unsafe_names() {
    for name in ["", "   ", "../evil", "/abs", "a/b", "a.b"] {
        assert!(
            config_file_path(name).is_err(),
            "имя {name:?} должно отклоняться"
        );
    }
    assert!(config_file_path("Limacina").is_ok());
}

#[tokio::test]
async fn save_config_rejects_unsafe_project_name() {
    let guard = LauncherDirGuard::acquire("config_save_unsafe").await;

    let config = ProjectConfig {
        project_name: "../evil".to_string(),
        ..ProjectConfig::default()
    };

    assert!(config.save_config().await.is_err());
    assert!(
        !guard.root().join("project/evil.toml").exists(),
        "конфиг не должен быть записан вне каталога конфигов"
    );
}

#[tokio::test]
async fn load_config_errors_on_corrupt_toml_without_side_effects() {
    let (_guard, config_dir) = seed_broken_project_config("Broken").await;
    let toml_path = config_dir.join("Broken.toml");

    assert!(load_config("Broken").await.is_err());
    assert!(toml_path.exists(), "load_config не трогает файл");
}

#[tokio::test]
async fn corrupt_toml_without_identity_fails_with_explicit_error() {
    let (_guard, config_dir) = seed_broken_project_config("Broken").await;
    let toml_path = config_dir.join("Broken.toml");

    let error = load_config_or_default("Broken")
        .await
        .expect_err("битый конфиг без опознаваемых полей не должен восстанавливаться молча");
    assert_missing_server_url_message(&error, "Broken");

    assert!(!toml_path.exists(), "битый файл убран с пути конфига");
    assert!(
        config_dir.join("Broken.toml.bak").exists(),
        "битый файл сохранён в бэкап"
    );

    if super::default_server_url().is_some() {
        return;
    }
    let repeat_error = load_config_or_default("Broken")
        .await
        .expect_err("повторный вызов после бэкапа не должен отдавать дефолт после явной ошибки");
    assert_missing_server_url_message(&repeat_error, "Broken");
    assert!(
        !config_dir.join("Broken.toml").exists(),
        "новый toml не должен появляться и после повторного вызова"
    );
}

#[tokio::test]
async fn missing_config_load_falls_back_to_default_without_server() {
    if super::default_server_url().is_some() {
        return;
    }
    let guard = LauncherDirGuard::acquire("config_load_missing_explicit").await;

    let config = load_config_or_default("Ghost")
        .await
        .expect("без сервера отсутствующий конфиг отдаётся дефолтом");
    assert_eq!(config.project_name, "Ghost");
    assert!(config.server_url.is_none());
    assert!(
        !guard
            .root()
            .join("project")
            .join("config")
            .join("Ghost.toml")
            .exists(),
        "toml не должен записываться, если сервер неизвестен"
    );
}

fn assert_missing_server_url_message(error: &anyhow::Error, project: &str) {
    assert!(
        error.to_string().contains(&format!(
            "У проекта {project} отсутствует server_url для восстановления"
        )),
        "ожидается явная ошибка про server_url: {error}"
    );
}

fn sample_config(name: &str) -> ProjectConfig {
    ProjectConfig {
        project_name: name.to_string(),
        mc_version: "1.20.1".to_string(),
        ..ProjectConfig::default()
    }
}

#[tokio::test]
async fn save_config_roundtrips_without_leftover_part() {
    let guard = LauncherDirGuard::acquire("config_atomic_save").await;

    sample_config("Atomic")
        .save_config()
        .await
        .expect("сохранение");

    let path = guard.root().join("project/config/Atomic.toml");
    assert!(path.exists(), "конфиг должен быть записан");
    assert!(
        part_files_in(path.parent().expect("родительская директория")).is_empty(),
        "временный файл .part не должен оставаться после успешной записи"
    );

    let loaded = load_config("Atomic")
        .await
        .expect("чтение сохранённого конфига");
    assert_eq!(loaded.project_name, "Atomic");
    assert_eq!(loaded.mc_version, "1.20.1");
}

#[tokio::test]
async fn interrupted_save_keeps_previous_config_intact() {
    let guard = LauncherDirGuard::acquire("config_part_leftover").await;

    sample_config("Interrupted")
        .save_config()
        .await
        .expect("сохранение");

    let path = guard.root().join("project/config/Interrupted.toml");
    let part = path.with_extension("toml.part");
    tokio::fs::write(&part, "not [valid toml")
        .await
        .expect("симуляция обрыва записи: остался .part");

    let loaded = load_config("Interrupted")
        .await
        .expect("предыдущий конфиг должен быть читаемым");
    assert_eq!(loaded.mc_version, "1.20.1");

    sample_config("Interrupted")
        .save_config()
        .await
        .expect("повторное сохранение");
    assert_eq!(
        part_files_in(path.parent().expect("родительская директория")),
        vec![part],
        "повторная запись не должна оставлять своих .part — чужой убирает стартовая чистка"
    );

    let again = load_config("Interrupted")
        .await
        .expect("чтение после повторного сохранения");
    assert_eq!(again.mc_version, "1.20.1");
}

async fn seeded_state(label: &str, name: &str) -> (LauncherDirGuard, Mutex<GlobalState>) {
    seeded_global_state(
        label,
        ProjectConfig {
            project_name: name.to_string(),
            mc_version: "1.20.1".to_string(),
            ..ProjectConfig::default()
        },
    )
    .await
}

#[tokio::test]
async fn concurrent_updates_keep_both_project_changes() {
    let (_guard, state) = seeded_state("project_config_concurrent", "RaceTwo").await;

    let (first, second) = tokio::join!(
        update_project_config(&state, async |config: &mut ProjectConfig| {
            config.java_path = Some("java-a".to_string());
            Ok(())
        }),
        update_project_config(&state, async |config: &mut ProjectConfig| {
            config.max_memory = "-Xmx8G".to_string();
            Ok(())
        }),
    );
    first.expect("первая мутация");
    second.expect("вторая мутация");

    let saved = load_config("RaceTwo").await.expect("чтение конфига");
    assert_eq!(saved.java_path.as_deref(), Some("java-a"));
    assert_eq!(
        saved.max_memory, "-Xmx8G",
        "параллельная мутация не должна теряться"
    );
}

mod recovery_tests {
    use crate::state::config::{
        load_config, load_config_or_default, load_repaired_project_config, refetch_project_config,
    };
    use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
    use crate::test_support::{
        launcher_config_body, mock_get, mock_get_expect, LauncherDirGuard, MockEnv,
    };
    use std::path::PathBuf;
    use tokio::sync::Mutex;

    fn config_dir(guard: &LauncherDirGuard) -> PathBuf {
        guard.root().join("project").join("config")
    }

    fn write_empty_version_toml(
        guard: &LauncherDirGuard,
        server_url: &str,
        cpu_cores: u16,
        auto_join_server: bool,
    ) -> String {
        std::fs::create_dir_all(config_dir(guard)).expect("создание config");
        let content = format!(
            "projectName = \"Solo\"\nmcVersion = \"\"\nmodLoader = \"vanilla\"\njvmArgs = []\nminMemory = \"-Xms512M\"\nmaxMemory = \"-Xmx4G\"\nonline = true\ninitialized = true\njavaPath = 'old/java.exe'\njavaVersion = 8\ncpuCores = {cpu_cores}\nautoJoinServer = {auto_join_server}\nserverUrl = \"{server_url}\"\n"
        );
        std::fs::write(config_dir(guard).join("Solo.toml"), &content)
            .expect("запись конфига с пустой версией");
        content
    }

    async fn assert_repaired_empty_version(
        server_url: &str,
        cpu_cores: u16,
        auto_join_server: bool,
    ) {
        let state = Mutex::new(GlobalState::default());

        let repaired = load_repaired_project_config(&state, "Solo")
            .await
            .expect("конфиг с пустой версией должен лечиться с сервера");

        assert_eq!(repaired.mc_version, "1.20.1");
        assert_eq!(repaired.mod_loader, ModLoader::Fabric);
        assert_eq!(repaired.loader_version.as_deref(), Some("0.19.3"));
        assert_eq!(
            repaired.java_path, None,
            "путь Java сбрасывается: старый ставился под неизвестную версию"
        );
        assert_eq!(repaired.java_version, None);
        assert_eq!(
            repaired.cpu_cores,
            Some(cpu_cores),
            "настройки пользователя сохраняются"
        );
        assert_eq!(repaired.auto_join_server, auto_join_server);
        assert!(
            !repaired.initialized,
            "версия могла смениться, нужна переустановка"
        );
        assert_eq!(
            repaired.server_url.as_deref(),
            Some(server_url),
            "адрес сервера проекта сохраняется"
        );

        let disk = load_config("Solo")
            .await
            .expect("починенный конфиг должен персиститься");
        assert_eq!(disk.mc_version, "1.20.1");
        assert_eq!(disk.mod_loader, ModLoader::Fabric);
        assert_eq!(disk.cpu_cores, Some(cpu_cores));
        assert_eq!(disk.auto_join_server, auto_join_server);
    }

    #[tokio::test]
    async fn missing_config_recovery_never_persists_an_empty_default() {
        let guard = LauncherDirGuard::acquire("config_recover_missing_offline").await;
        let state = Mutex::new(GlobalState::default());

        let result = load_repaired_project_config(&state, "Solo").await;

        match result {
            Ok(config) => {
                assert!(
                    !config.mc_version.trim().is_empty(),
                    "серверное восстановление не должно отдавать пустую версию: {config:?}"
                );
                let disk = load_config("Solo")
                    .await
                    .expect("восстановленный конфиг должен персиститься");
                assert!(
                    !disk.mc_version.trim().is_empty(),
                    "на диске не должно оказаться пустого дефолта: {disk:?}"
                );
            }
            Err(_) => {
                assert!(
                    !config_dir(&guard).join("Solo.toml").exists(),
                    "при недоступном сервере пустой дефолтный конфиг не должен попадать на диск: {}",
                    guard.root().display()
                );
            }
        }
    }

    #[tokio::test]
    async fn empty_online_version_is_refetched_and_user_fields_kept() {
        let MockEnv {
            dir: guard,
            mut server,
        } = MockEnv::acquire("config_repair_empty_version").await;
        let body = launcher_config_body("Ignored", "fabric", Some("0.19.3"), None, None);
        let mock = mock_get(&mut server, "/v1/launcher/config", 200, &body).await;
        let server_url = server.url();
        write_empty_version_toml(&guard, &server_url, 3, true);

        assert_repaired_empty_version(&server_url, 3, true).await;
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn offline_profile_with_empty_version_is_left_untouched() {
        let guard = LauncherDirGuard::acquire("config_repair_offline_skip").await;
        std::fs::create_dir_all(config_dir(&guard)).expect("создание config");
        std::fs::write(
            config_dir(&guard).join("Solo.toml"),
            "projectName = \"Solo\"\nmcVersion = \"\"\nmodLoader = \"vanilla\"\njvmArgs = []\nminMemory = \"-Xms512M\"\nmaxMemory = \"-Xmx4G\"\nonline = false\n",
        )
        .expect("запись офлайн-конфига");
        let state = Mutex::new(GlobalState::default());

        let config = load_repaired_project_config(&state, "Solo")
            .await
            .expect("офлайн-конфиг читается как есть");

        assert!(!config.online);
        assert_eq!(config.mc_version, "");
        assert!(
            config.server_url.is_none(),
            "офлайн-профиль не должен ходить на сервер"
        );
    }

    #[tokio::test]
    async fn repair_empty_version_server_failure_keeps_original_toml() {
        let MockEnv {
            dir: guard,
            mut server,
        } = MockEnv::acquire("config_repair_server_failure").await;
        let mock = mock_get(
            &mut server,
            "/v1/launcher/config",
            500,
            "internal server error",
        )
        .await;
        let original_toml = write_empty_version_toml(&guard, &server.url(), 2, false);
        let state = Mutex::new(GlobalState::default());

        let result = load_repaired_project_config(&state, "Solo").await;

        assert!(
            result.is_err(),
            "ошибка сервера должна пробрасываться наружу"
        );
        let disk = std::fs::read_to_string(config_dir(&guard).join("Solo.toml"))
            .expect("оригинальный файл должен сохраниться на диске");
        assert_eq!(
            disk, original_toml,
            "содержимое файла не должно меняться при ошибке сервера"
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn recover_corrupt_config_server_failure_does_not_write_partial() {
        let MockEnv {
            dir: guard,
            mut server,
        } = MockEnv::acquire("config_recover_corrupt_failure").await;
        let mock = mock_get(
            &mut server,
            "/v1/launcher/config",
            503,
            "service unavailable",
        )
        .await;
        std::fs::create_dir_all(config_dir(&guard)).expect("создание config");
        std::fs::write(config_dir(&guard).join("Solo.toml"), "not [valid toml")
            .expect("битый конфиг");
        let state = Mutex::new(GlobalState {
            project_config: ProjectConfig {
                project_name: "Solo".to_string(),
                server_url: Some(server.url()),
                ..ProjectConfig::default()
            },
            ..GlobalState::default()
        });

        let result = load_repaired_project_config(&state, "Solo").await;

        assert!(
            result.is_err(),
            "ошибка сервера должна пробрасываться наружу"
        );
        assert!(
            !config_dir(&guard).join("Solo.toml").exists(),
            "битый файл должен быть удалён бэкап-логикой до попытки восстановления"
        );
        let backup_path = config_dir(&guard).join("Solo.toml.bak");
        assert!(
            backup_path.exists(),
            "бэкап битого файла создаётся до попытки восстановления"
        );
        assert_eq!(
            std::fs::read_to_string(&backup_path).expect("чтение бэкапа"),
            "not [valid toml",
            "в бэкапе сохраняется содержимое битого файла"
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn repair_empty_version_refetch_fails_keeps_toml() {
        let MockEnv {
            dir: guard,
            mut server,
        } = MockEnv::acquire("config_repair_refetch_fails").await;
        let mock = mock_get(
            &mut server,
            "/v1/launcher/config",
            500,
            "internal server error",
        )
        .await;
        let original_toml = write_empty_version_toml(&guard, &server.url(), 4, true);
        let state = Mutex::new(GlobalState::default());

        let result = load_repaired_project_config(&state, "Solo").await;

        assert!(
            result.is_err(),
            "ошибка сервера должна пробрасываться наружу"
        );
        let disk = std::fs::read_to_string(config_dir(&guard).join("Solo.toml"))
            .expect("оригинальный файл должен сохраниться на диске");
        assert_eq!(
            disk, original_toml,
            "содержимое файла не должно меняться при ошибке сервера"
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn repair_empty_version_refetch_succeeds_replaces_config() {
        let MockEnv {
            dir: guard,
            mut server,
        } = MockEnv::acquire("config_repair_refetch_succeeds").await;
        let body = launcher_config_body("Ignored", "fabric", Some("0.19.3"), None, None);
        let mock = mock_get(&mut server, "/v1/launcher/config", 200, &body).await;
        let server_url = server.url();
        write_empty_version_toml(&guard, &server_url, 2, false);

        assert_repaired_empty_version(&server_url, 2, false).await;
        mock.assert_async().await;
    }

    fn broken_toml_body(name: &str, server_url: Option<&str>) -> String {
        let server_line = server_url
            .map(|url| format!("serverUrl = \"{url}\"\n"))
            .unwrap_or_default();
        format!(
            "projectName = \"{name}\"\nmcVersion = \"1.16.5\"\nonline = true\n{server_line}projectName = \"{name}\" + незакрытая скобка\n"
        )
    }

    fn write_broken_toml(guard: &LauncherDirGuard, name: &str, server_url: Option<&str>) {
        std::fs::create_dir_all(config_dir(guard)).expect("создание config");
        std::fs::write(
            config_dir(guard).join(format!("{name}.toml")),
            broken_toml_body(name, server_url),
        )
        .expect("запись битого конфига");
    }

    fn assert_missing_server_url_error(error: &anyhow::Error, project: &str) {
        assert!(
            error.to_string().contains(&format!(
                "У проекта {project} отсутствует server_url для восстановления"
            )),
            "ожидается явная ошибка про server_url: {error}"
        );
    }

    #[tokio::test]
    async fn refetch_project_config_restores_missing_toml_from_server() {
        let MockEnv {
            dir: _guard,
            mut server,
        } = MockEnv::acquire("config_refetch_restore").await;
        let body = launcher_config_body("Ignored", "fabric", Some("0.19.3"), None, None);
        let mock = mock_get(&mut server, "/v1/launcher/config", 200, &body).await;

        let config = refetch_project_config("Solo", Some(&server.url()))
            .await
            .expect("конфиг должен восстановиться с сервера");

        assert_eq!(config.project_name, "Solo");
        assert_eq!(config.server_url.as_deref(), Some(server.url().as_str()));
        assert_eq!(config.mc_version, "1.20.1");
        let disk = load_config("Solo")
            .await
            .expect("восстановленный конфиг должен персиститься");
        assert_eq!(disk.project_name, "Solo");
        assert_eq!(disk.server_url.as_deref(), Some(server.url().as_str()));
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn recover_corrupt_cold_start_preserves_server_url() {
        let MockEnv {
            dir: guard,
            mut server,
        } = MockEnv::acquire("config_recover_cold_start").await;
        let body = launcher_config_body("Ignored", "fabric", Some("0.19.3"), None, None);
        let mock = mock_get(&mut server, "/v1/launcher/config", 200, &body).await;
        write_broken_toml(&guard, "Solo", Some(&server.url()));
        let state = Mutex::new(GlobalState::default());

        let recovered = load_repaired_project_config(&state, "Solo")
            .await
            .expect("битый конфиг должен восстановиться с адресом из файла");

        assert_eq!(
            recovered.server_url.as_deref(),
            Some(server.url().as_str()),
            "адрес сервера проекта спасается из битого файла"
        );
        let disk = load_config("Solo")
            .await
            .expect("восстановленный конфиг должен персиститься");
        assert_eq!(
            disk.server_url.as_deref(),
            Some(server.url().as_str()),
            "на диске прежний serverUrl"
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn recover_corrupt_without_server_url_fails_clean() {
        if crate::utils::env_info::default_server_url().is_some() {
            return;
        }
        let guard = LauncherDirGuard::acquire("config_recover_no_url").await;
        write_broken_toml(&guard, "Solo", None);
        let state = Mutex::new(GlobalState::default());

        let corrupt_error = load_repaired_project_config(&state, "Solo")
            .await
            .expect_err("без спасаемого адреса восстановление должно падать");
        assert_missing_server_url_error(&corrupt_error, "Solo");

        assert!(
            !config_dir(&guard).join("Solo.toml").exists(),
            "новый toml не должен появляться"
        );
        assert!(
            config_dir(&guard).join("Solo.toml.bak").exists(),
            "битый файл должен уехать в .bak"
        );

        let missing_error = load_repaired_project_config(&state, "Solo")
            .await
            .expect_err("потерянный файл должен давать ту же явную ошибку");
        assert_missing_server_url_error(&missing_error, "Solo");
        assert!(
            !config_dir(&guard).join("Solo.toml").exists(),
            "новый toml не должен появляться и после повторного вызова"
        );
    }

    #[tokio::test]
    async fn recover_does_not_use_foreign_active_project_url() {
        let MockEnv {
            dir: guard,
            mut server,
        } = MockEnv::acquire("config_recover_foreign_url").await;
        let mut foreign_server = mockito::Server::new_async().await;
        let body = launcher_config_body("Ignored", "fabric", Some("0.19.3"), None, None);
        let foreign_mock =
            mock_get_expect(&mut foreign_server, "/v1/launcher/config", 200, &body, 0).await;
        let mock = mock_get(&mut server, "/v1/launcher/config", 200, &body).await;
        write_broken_toml(&guard, "A", Some(&server.url()));
        let state = Mutex::new(GlobalState {
            project_config: ProjectConfig {
                project_name: "B".to_string(),
                server_url: Some(foreign_server.url()),
                ..ProjectConfig::default()
            },
            ..GlobalState::default()
        });

        let recovered = load_repaired_project_config(&state, "A")
            .await
            .expect("проект A должен восстановиться со своим адресом");

        assert_eq!(
            recovered.server_url.as_deref(),
            Some(server.url().as_str()),
            "адрес берётся из файла проекта A, а не из активного проекта B"
        );
        let disk = load_config("A")
            .await
            .expect("конфиг A должен персиститься");
        assert_eq!(disk.server_url.as_deref(), Some(server.url().as_str()));
        mock.assert_async().await;
        foreign_mock.assert_async().await;
    }

    #[tokio::test]
    async fn load_config_or_default_salvages_server_url_transiently() {
        let guard = LauncherDirGuard::acquire("config_recover_transient_salvage").await;
        let salvaged_url = "https://project.example.com";
        write_broken_toml(&guard, "Solo", Some(salvaged_url));

        let config = load_config_or_default("Solo")
            .await
            .expect("битый конфиг не должен ломать профиль");

        assert_eq!(
            config.server_url.as_deref(),
            Some(salvaged_url),
            "адрес спасается из битого файла"
        );
        assert_eq!(
            config.resolved_server_url().as_deref(),
            Some(salvaged_url),
            "resolved_server_url указывает на прежний сервер"
        );
        let disk = load_config("Solo")
            .await
            .expect("восстановленный конфиг должен персиститься");
        assert_eq!(
            disk.server_url.as_deref(),
            Some(salvaged_url),
            "на диске прежний serverUrl"
        );
        assert!(
            config_dir(&guard).join("Solo.toml.bak").exists(),
            "битый файл должен уезжать в .bak"
        );
    }
}
