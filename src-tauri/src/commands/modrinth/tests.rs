use super::*;

#[cfg(test)]
mod modrinth_id_tests {
    use crate::modrinth::modset::ensure_modrinth_id;
    use crate::utils::errors::LauncherError;

    #[test]
    fn plain_ids_and_slugs_pass() {
        for id in [
            "AANobbMI",
            "sodium",
            "fabric-api_2",
            "create-1-20-1",
            "0123456789",
        ] {
            ensure_modrinth_id(id, "мода")
                .unwrap_or_else(|e| panic!("корректный идентификатор {id} отклонён: {e:#}"));
        }
    }

    #[test]
    fn url_shaped_and_traversal_ids_are_rejected() {
        for id in [
            "",
            "../evil",
            "mods/../../escape",
            "sodium?facet=x",
            "sodium#fragment",
            "sodium&other=1",
            "two words",
            "id:colon",
            "id%20encoded",
        ] {
            let error = ensure_modrinth_id(id, "мода")
                .err()
                .unwrap_or_else(|| panic!("некорректный идентификатор {id:?} прошёл проверку"));
            assert!(
                matches!(
                    error.downcast_ref::<LauncherError>(),
                    Some(LauncherError::InvalidInput(_))
                ),
                "ожидается InvalidInput для {id:?}: {error:#}"
            );
            assert!(
                error.to_string().contains("идентификатор мода"),
                "ошибка должна называть проблему: {error:#}"
            );
        }
    }

    #[test]
    fn oversized_id_is_rejected() {
        let long = "a".repeat(129);
        assert!(ensure_modrinth_id(&long, "мода").is_err());
        let boundary = "a".repeat(128);
        ensure_modrinth_id(&boundary, "мода").expect("граничная длина допустима");
    }
}

#[cfg(test)]
mod profile_context_tests {
    use super::profile_context;
    use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
    use tokio::sync::Mutex;

    fn state_with_loader(loader: ModLoader) -> Mutex<GlobalState> {
        Mutex::new(GlobalState {
            project_config: ProjectConfig {
                project_name: "VanillaCheck".to_string(),
                mc_version: "1.21.1".to_string(),
                mod_loader: loader,
                online: false,
                ..ProjectConfig::default()
            },
            ..GlobalState::default()
        })
    }

    #[tokio::test]
    async fn vanilla_profile_is_blocked_with_explicit_message() {
        let state = state_with_loader(ModLoader::Vanilla);

        let error = profile_context(&state)
            .await
            .expect_err("профиль без лоадера не должен искать и ставить моды");
        assert!(
            error.to_string().contains("загрузчик модов"),
            "ошибка должна объяснять причину: {error:#}"
        );
    }

    #[tokio::test]
    async fn loader_profile_passes_with_loader_filter() {
        for loader in [ModLoader::Fabric, ModLoader::Forge, ModLoader::NeoForge] {
            let state = state_with_loader(loader.clone());
            let profile = profile_context(&state)
                .await
                .unwrap_or_else(|e| panic!("профиль с лоадером должен проходить: {e:#}"));
            assert!(
                profile.loaders.len() == 1,
                "для {:?} должен передаваться ровно один лоадер-фильтр",
                loader
            );
        }
    }
}

#[cfg(test)]
mod modset_command_tests {
    use super::{install_context, modrinth_export_save, modrinth_import_preview};
    use crate::modrinth::modset::{parse_modset, ModsetRecord, MODSET_SOURCE};
    use crate::modrinth::test_support::record;
    use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
    use crate::test_support::{part_files_in, LauncherDirGuard, TempDir};
    use tokio::sync::Mutex;

    #[tokio::test]
    async fn export_save_appends_extension_and_writes_atomically() {
        let dir = TempDir::new("modset_cmd_append");
        let path = dir.0.join("my-mods");

        modrinth_export_save(
            path.to_string_lossy().as_ref().to_string(),
            vec![record(MODSET_SOURCE, Some("AAA"), None, Some("ver1"))],
        )
        .await
        .expect("сохранение набора");

        let target = dir.0.join("my-mods.limmods.json");
        assert!(target.exists(), "расширение должно добавляться");
        let content = std::fs::read_to_string(&target).expect("чтение файла набора");
        let parsed = parse_modset(&content).expect("записанный файл читается парсером");
        assert_eq!(parsed.format_version, 1);
        assert_eq!(parsed.entries[0].project_id.as_deref(), Some("AAA"));
        assert!(
            part_files_in(&dir.0).is_empty(),
            "атомарная запись не оставляет .part"
        );
    }

    #[tokio::test]
    async fn export_save_keeps_existing_extension() {
        let dir = TempDir::new("modset_cmd_keep");
        let path = dir.0.join("pack.limmods.json");

        modrinth_export_save(
            path.to_string_lossy().as_ref().to_string(),
            vec![record(MODSET_SOURCE, Some("AAA"), None, Some("ver1"))],
        )
        .await
        .expect("сохранение набора");

        assert!(path.exists());
        assert!(!dir.0.join("pack.limmods.json.limmods.json").exists());
    }

    #[tokio::test]
    async fn export_save_rejects_relative_path() {
        let error = modrinth_export_save(
            "relative/dir/mods".to_string(),
            vec![record(MODSET_SOURCE, Some("AAA"), None, Some("ver1"))],
        )
        .await
        .expect_err("относительный путь отклоняется");
        assert!(error.message.contains("абсолютным"), "{}", error.message);
    }

    #[tokio::test]
    async fn export_save_rejects_reserved_manifest_name() {
        let dir = TempDir::new("modset_cmd_reserved");
        let path = dir.0.join("modrinth.json");

        let error = modrinth_export_save(
            path.to_string_lossy().as_ref().to_string(),
            vec![record(MODSET_SOURCE, Some("AAA"), None, Some("ver1"))],
        )
        .await
        .expect_err("имя внутреннего манифеста запрещено");

        assert!(
            error.message.contains("зарезервировано"),
            "{}",
            error.message
        );
        assert!(!path.exists(), "манифест bookkeeping не перезаписывается");
    }

    #[tokio::test]
    async fn export_save_rejects_bad_records_before_write() {
        let dir = TempDir::new("modset_cmd_bad_records");
        let mut url_shaped = record(MODSET_SOURCE, Some("AAA"), None, Some("ver1"));
        url_shaped.project_id = Some("sodium?facet=x".to_string());
        let foreign = ModsetRecord {
            source: "curseforge".to_string(),
            ..record(MODSET_SOURCE, Some("AAA"), None, Some("ver1"))
        };
        for bad in [url_shaped, foreign] {
            let path = dir.0.join("out.limmods.json");
            let error =
                modrinth_export_save(path.to_string_lossy().as_ref().to_string(), vec![bad])
                    .await
                    .expect_err("некорректная запись отклоняется до записи файла");
            assert_eq!(error.code, "invalid_input", "{}", error.message);
            assert!(
                !path.exists(),
                "файл не должен создаваться: {}",
                error.message
            );
        }
    }

    #[tokio::test]
    async fn import_preview_parses_without_profile_or_state() {
        let error = modrinth_import_preview("{ не json".to_string())
            .await
            .err()
            .expect("битый файл даёт понятную ошибку");
        assert!(error.message.contains("JSON"), "{}", error.message);

        let preview = modrinth_import_preview(
            r#"{"format_version": 1, "mods": [{"source": "modrinth", "project_id": "AAA", "title": "Mod A"}]}"#
                .to_string(),
        )
        .await
        .expect("превью без профиля и сети");
        assert_eq!(preview.format_version, 1);
        assert_eq!(preview.entries.len(), 1);
        assert_eq!(preview.entries[0].title.as_deref(), Some("Mod A"));
    }

    #[tokio::test]
    async fn import_apply_is_gated_for_vanilla_profile() {
        let _dir = LauncherDirGuard::acquire("modset_cmd_gate").await;
        let state = Mutex::new(GlobalState {
            project_config: ProjectConfig {
                project_name: "VanillaCheck".to_string(),
                mc_version: "1.21.1".to_string(),
                mod_loader: ModLoader::Vanilla,
                online: false,
                ..ProjectConfig::default()
            },
            ..GlobalState::default()
        });

        let error = install_context(&state)
            .await
            .err()
            .expect("Vanilla-профиль не должен импортировать наборы модов");
        assert!(
            error.to_string().contains("загрузчик модов"),
            "ошибка должна объяснять причину: {error:#}"
        );
    }
}
