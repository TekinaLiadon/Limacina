use super::*;

#[test]
fn session_tokens_debug_masks_access_token() {
    let session = SessionTokens {
        access_token: "access-secret-value".to_string(),
        uuid: "uuid-1".to_string(),
        username: "Steve".to_string(),
        project_name: "Cordelia".to_string(),
    };

    let rendered = format!("{session:?}");

    assert!(
        !rendered.contains("access-secret-value"),
        "access_token не должен попадать в Debug: {rendered}"
    );
    assert!(rendered.contains("[redacted]"));
    assert!(
        rendered.contains("Steve"),
        "ник не секретен и остаётся в Debug: {rendered}"
    );
}

#[test]
fn project_config_toml_round_trip_with_server_url() {
    let config = ProjectConfig {
        project_name: "Cordelia".to_string(),
        mc_version: "1.21.1".to_string(),
        mod_loader: ModLoader::NeoForge,
        loader_version: Some("21.1.234".to_string()),
        java_version: Some(21),
        jvm_args: vec!["-XX:+UseG1GC".to_string()],
        server_url: Some("http://mc.example.com:3000".to_string()),
        ..ProjectConfig::default()
    };

    let toml_string = toml::to_string_pretty(&config).expect("сериализация в TOML");
    let parsed: ProjectConfig = toml::from_str(&toml_string).expect("разбор TOML");

    assert_eq!(parsed.project_name, "Cordelia");
    assert_eq!(parsed.mod_loader, ModLoader::NeoForge);
    assert_eq!(parsed.java_version, Some(21));
    assert_eq!(parsed.jvm_args, vec!["-XX:+UseG1GC".to_string()]);
    assert_eq!(
        parsed.server_url.as_deref(),
        Some("http://mc.example.com:3000")
    );
    assert!(parsed.online);
}

#[test]
fn offline_project_config_toml_round_trip() {
    let config = ProjectConfig {
        project_name: "Sandbox".to_string(),
        mc_version: "1.20.4".to_string(),
        mod_loader: ModLoader::Fabric,
        loader_version: Some("0.16.9".to_string()),
        online: false,
        ..ProjectConfig::default()
    };

    let toml_string = toml::to_string_pretty(&config).expect("сериализация в TOML");
    let parsed: ProjectConfig = toml::from_str(&toml_string).expect("разбор TOML");

    assert!(!parsed.online);
    assert_eq!(parsed.server_url, None);
    assert_eq!(parsed.mod_loader, ModLoader::Fabric);
}

#[test]
fn project_config_toml_round_trip_with_auto_join_server() {
    let config = ProjectConfig {
        project_name: "Cordelia".to_string(),
        mc_version: "1.21.1".to_string(),
        auto_join_server: true,
        ..ProjectConfig::default()
    };

    let toml_string = toml::to_string_pretty(&config).expect("сериализация в TOML");
    assert!(toml_string.contains("autoJoinServer = true"));
    let parsed: ProjectConfig = toml::from_str(&toml_string).expect("разбор TOML");
    assert!(parsed.auto_join_server);
}

#[test]
fn old_config_without_new_fields_stays_online() {
    let toml_string = r#"
projectName = "Cordelia"
mcVersion = "1.21.1"
modLoader = "neoforge"
jvmArgs = []
minMemory = "-Xms512M"
maxMemory = "-Xmx4G"
"#;

    let parsed: ProjectConfig = toml::from_str(toml_string).expect("разбор старого TOML");
    assert!(parsed.online);
    assert!(!parsed.initialized);
    assert_eq!(parsed.java_version, None);
    assert_eq!(parsed.server_url, None);
    assert_eq!(
        parsed.cpu_cores, None,
        "старый конфиг без cpuCores читается как «Авто»"
    );
}

#[test]
fn project_config_toml_round_trip_with_cpu_cores() {
    let config = ProjectConfig {
        project_name: "Cordelia".to_string(),
        mc_version: "1.21.1".to_string(),
        cpu_cores: Some(4),
        ..ProjectConfig::default()
    };

    let toml_string = toml::to_string_pretty(&config).expect("сериализация в TOML");
    assert!(toml_string.contains("cpuCores = 4"));
    let parsed: ProjectConfig = toml::from_str(&toml_string).expect("разбор TOML");

    assert_eq!(parsed.cpu_cores, Some(4));
}

#[test]
fn sync_folders_default_to_mods_and_keep_explicit_empty_list() {
    let old = r#"
projectName = "Cordelia"
mcVersion = "1.21.1"
modLoader = "fabric"
jvmArgs = []
minMemory = "-Xms512M"
maxMemory = "-Xmx4G"
"#;
    let parsed: ProjectConfig = toml::from_str(old).expect("старый TOML без syncFolders");
    assert_eq!(parsed.sync_folders, vec!["mods".to_string()]);
    assert!(
        parsed.additive_folders.is_empty(),
        "без additiveFolders список добавочных папок пуст"
    );

    let empty = format!("{old}\nsyncFolders = []\n");
    let parsed_empty: ProjectConfig = toml::from_str(&empty).expect("TOML с пустым syncFolders");
    assert!(parsed_empty.sync_folders.is_empty());
}

#[test]
fn additive_folders_load_from_toml_and_default_to_empty() {
    let missing: ProjectConfig = toml::from_str(
        r#"
projectName = "Cordelia"
mcVersion = "1.21.1"
modLoader = "fabric"
jvmArgs = []
minMemory = "-Xms512M"
maxMemory = "-Xmx4G"
"#,
    )
    .expect("TOML без additiveFolders");
    assert!(missing.additive_folders.is_empty());

    let explicit: ProjectConfig = toml::from_str(
        r#"
projectName = "Cordelia"
mcVersion = "1.21.1"
modLoader = "fabric"
jvmArgs = []
minMemory = "-Xms512M"
maxMemory = "-Xmx4G"
syncFolders = ["mods"]
additiveFolders = ["configs", "resourcepacks"]
"#,
    )
    .expect("TOML с additiveFolders");
    assert_eq!(
        explicit.additive_folders,
        vec!["configs".to_string(), "resourcepacks".to_string()]
    );
}

#[test]
fn normalize_additive_folders_cleans_paths_and_excludes_sync_overlap() {
    let sync = vec!["mods".to_string(), "strict/sub".to_string()];
    let additive = vec![
        " configs/ ".to_string(),
        "configs\\nested".to_string(),
        "resourcepacks".to_string(),
        "configs".to_string(),
        "mods".to_string(),
        "mods/extra".to_string(),
        "strict".to_string(),
        "strict/sub".to_string(),
        "strict/sub/nested".to_string(),
        "../escape".to_string(),
        "optional-mods".to_string(),
        "optional-mods/extra".to_string(),
        ".".to_string(),
    ];

    assert_eq!(
        normalize_additive_folders(&additive, &sync),
        vec![
            "configs".to_string(),
            "configs/nested".to_string(),
            "resourcepacks".to_string()
        ]
    );
    let config = ProjectConfig {
        sync_folders: sync,
        additive_folders: additive,
        ..ProjectConfig::default()
    };
    assert_eq!(
        config.normalized_additive_folders(),
        vec![
            "configs".to_string(),
            "configs/nested".to_string(),
            "resourcepacks".to_string()
        ]
    );
}

#[test]
fn normalize_sync_folders_cleans_paths_and_skips_optional_mods() {
    let folders = vec![
        " mods/ ".to_string(),
        "/config".to_string(),
        "config\\sub".to_string(),
        "mods".to_string(),
        "../escape".to_string(),
        "optional-mods".to_string(),
        "optional-mods/extra".to_string(),
        ".".to_string(),
        "a/../b".to_string(),
    ];

    assert_eq!(
        normalize_sync_folders(&folders),
        vec![
            "mods".to_string(),
            "config".to_string(),
            "config/sub".to_string()
        ]
    );
}

#[test]
fn normalize_unique_folders_skips_duplicates_and_rejected_names() {
    let folders = vec![
        " mods/ ".to_string(),
        "mods".to_string(),
        "../escape".to_string(),
        "config\\sub".to_string(),
        "config/sub".to_string(),
    ];

    assert_eq!(
        normalize_unique_folders(&folders, |_| true),
        vec!["mods".to_string(), "config/sub".to_string()]
    );
}

#[test]
fn normalize_unique_folders_applies_keep_to_normalized_names() {
    let folders = vec![
        " mods/ ".to_string(),
        "configs".to_string(),
        "optional-mods".to_string(),
    ];

    assert_eq!(
        normalize_unique_folders(&folders, |folder| folder.starts_with("mod")),
        vec!["mods".to_string()]
    );
}

#[test]
fn normalize_unique_folders_returns_empty_for_empty_input() {
    assert!(normalize_unique_folders(&[], |_| true).is_empty());
}

#[test]
fn session_returns_active_session_tokens() {
    let state = state_with_tokens();

    let session = state.session().expect("сессия должна быть доступна");
    assert_eq!(session.access_token, "access-1");
    assert_eq!(session.project_name, "Cordelia");
}

#[test]
fn session_uuid_and_username_clone_active_session_fields() {
    let state = state_with_tokens();

    assert_eq!(state.session_uuid().expect("uuid сессии"), "uuid-1");
    assert_eq!(state.session_username().expect("ник сессии"), "Steve");
}

#[test]
fn session_accessors_return_no_session_without_active_session() {
    let state = GlobalState::default();

    let errors = [
        state.session().expect_err("session без сессии"),
        state.session_uuid().expect_err("session_uuid без сессии"),
        state
            .session_username()
            .expect_err("session_username без сессии"),
        state
            .session_for_project("OtherProj")
            .expect_err("session_for_project без сессии"),
    ];
    for error in errors {
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::NoSession)
            ),
            "ожидается NoSession: {error:#}"
        );
    }
}

#[test]
fn session_for_project_accepts_matching_project() {
    let state = state_with_tokens();

    let session = state
        .session_for_project("Cordelia")
        .expect("сессия своего проекта доступна");
    assert_eq!(session.access_token, "access-1");
}

#[test]
fn session_for_project_rejects_foreign_project_with_both_names() {
    let state = state_with_tokens();

    let error = state
        .session_for_project("OtherProj")
        .expect_err("чужой проект должен отклоняться");
    match error.downcast_ref::<LauncherError>() {
        Some(LauncherError::SessionMismatch(session_project, requested)) => {
            assert_eq!(session_project, "Cordelia");
            assert_eq!(requested, "OtherProj");
        }
        other => panic!("ожидается SessionMismatch: {other:?}"),
    }
    assert!(
        error
            .to_string()
            .contains("Сессия принадлежит проекту \"Cordelia\", а запускается \"OtherProj\""),
        "текст ошибки должен называть оба проекта: {error}"
    );
}

fn state_with_tokens() -> GlobalState {
    GlobalState {
        session: Some(SessionTokens {
            access_token: "access-1".to_string(),
            uuid: "uuid-1".to_string(),
            username: "Steve".to_string(),
            project_name: "Cordelia".to_string(),
        }),
        ..GlobalState::default()
    }
}

#[test]
fn resolved_server_url_prefers_project_value() {
    let config = ProjectConfig {
        server_url: Some("mc.example.com:3000/".to_string()),
        ..ProjectConfig::default()
    };
    assert_eq!(
        config.resolved_server_url().as_deref(),
        Some("https://mc.example.com:3000")
    );

    let empty = ProjectConfig {
        server_url: Some("   ".to_string()),
        ..ProjectConfig::default()
    };
    assert_eq!(empty.resolved_server_url(), default_server_url());
    assert_eq!(
        ProjectConfig::default().resolved_server_url(),
        default_server_url()
    );
}

#[test]
fn resolved_server_url_registers_project_url_for_redaction() {
    let config = ProjectConfig {
        server_url: Some("http://10.7.7.7:9000/".to_string()),
        ..ProjectConfig::default()
    };
    assert_eq!(
        config.resolved_server_url().as_deref(),
        Some("http://10.7.7.7:9000")
    );

    let redacted = crate::utils::tauri_err::redact_known_server_urls(
        "Сервер http://10.7.7.7:9000 вернул 500".to_string(),
    );
    assert!(
        !redacted.contains("10.7.7.7"),
        "адрес проекта должен маскироваться после resolved_server_url: {redacted}"
    );
    assert_eq!(
        redacted, "Сервер <адрес сервера> вернул 500",
        "адрес заменяется той же заглушкой, что и адрес сборки"
    );
}
