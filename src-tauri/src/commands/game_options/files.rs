use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tokio::fs;

use super::format::{uses_normalized_fov, OPTIONS_RESOURCE_PACK_PREFIX};
use super::{
    merge_options, parse_options, parse_options_version, GameOptions, GameOptionsData,
    GLOBAL_OPTIONS_FILE, OPTIONS_FILE, PENDING_OPTIONS_FILE, SETTINGS_DIR_NAME,
};
use crate::log_err;
use crate::log_info;
use crate::state::config::{ensure_project_selected, load_config_or_default};
use crate::utils::download_file::{read_to_string_opt, write_atomic};
use crate::utils::env_info::{is_safe_relative_path, launcher_path};
use crate::utils::errors::LauncherError;

pub(super) fn ensure_safe_project_name(project_name: &str) -> Result<()> {
    if !is_safe_relative_path(project_name) {
        return Err(LauncherError::InvalidInput(format!(
            "Некорректное имя проекта: {project_name}"
        ))
        .into());
    }
    Ok(())
}

pub(super) fn options_file_path(project_name: &str) -> Result<PathBuf> {
    ensure_safe_project_name(project_name)?;
    Ok(launcher_path(Some(project_name))?.join(OPTIONS_FILE))
}

pub(super) fn global_options_file_path() -> Result<PathBuf> {
    Ok(launcher_path(None)?
        .join(SETTINGS_DIR_NAME)
        .join(GLOBAL_OPTIONS_FILE))
}

pub(super) fn pending_options_path(project_name: &str) -> Result<PathBuf> {
    ensure_safe_project_name(project_name)?;
    Ok(launcher_path(Some(project_name))?.join(PENDING_OPTIONS_FILE))
}

pub(super) async fn read_pending_options(project_name: &str) -> Result<Option<GameOptions>> {
    let path = pending_options_path(project_name)?;
    let Some(content) = read_to_string_opt(&path).await? else {
        return Ok(None);
    };
    match serde_json::from_str::<GameOptions>(&content) {
        Ok(options) => Ok(Some(options)),
        Err(e) => {
            log_err!("[game-options] Повреждён файл отложенных настроек игры {path:?}: {e}");
            Ok(None)
        }
    }
}

pub(super) async fn write_pending_options(project_name: &str, options: &GameOptions) -> Result<()> {
    let path = pending_options_path(project_name)?;
    let content = serde_json::to_string_pretty(options)
        .context("Не удалось сериализовать отложенные настройки игры")?;
    write_options_file(&path, &content).await
}

pub(super) async fn clear_pending_options(project_name: &str) -> Result<()> {
    let path = pending_options_path(project_name)?;
    match fs::remove_file(&path).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => {
            Err(e).with_context(|| format!("Не удалось удалить отложенные настройки игры {path:?}"))
        }
    }
}

pub async fn install_options_for_project(
    project_name: &str,
    options: Option<&GameOptions>,
) -> Result<Option<GameOptions>> {
    if options.is_some() {
        return Ok(options.cloned());
    }
    read_pending_options(project_name).await
}

pub async fn clear_pending_after_install(project_name: &str, game_dir: &Path) -> Result<()> {
    let ready = read_to_string_opt(&game_dir.join(OPTIONS_FILE))
        .await?
        .is_some_and(|content| parse_options_version(&content).is_some());
    if ready {
        clear_pending_options(project_name).await?;
    }
    Ok(())
}

pub(super) async fn list_resource_packs(project_name: &str) -> Result<Vec<String>> {
    ensure_safe_project_name(project_name)?;
    let dir = launcher_path(Some(project_name))?.join("resourcepacks");
    let mut packs = Vec::new();
    let mut entries = match fs::read_dir(&dir).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(packs),
        Err(e) => {
            return LauncherError::classify(
                Err(e).with_context(|| format!("Не удалось прочитать {:?}", dir)),
                LauncherError::DiskIo,
            );
        }
    };
    while let Some(entry) = LauncherError::classify(
        entries
            .next_entry()
            .await
            .context("Не удалось прочитать запись в папке ресурсных пакетов"),
        LauncherError::DiskIo,
    )? {
        let path = entry.path();
        let is_pack = match fs::metadata(&path).await {
            Ok(metadata) if metadata.is_file() => true,
            Ok(metadata) if metadata.is_dir() => fs::metadata(path.join("pack.mcmeta"))
                .await
                .map(|meta| meta.is_file())
                .unwrap_or(false),
            _ => false,
        };
        if is_pack {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                packs.push(format!("{OPTIONS_RESOURCE_PACK_PREFIX}{name}"));
            }
        }
    }
    packs.sort();
    Ok(packs)
}
pub(super) fn normalize_resource_packs(resource_packs: &mut [String], available_packs: &[String]) {
    for pack in resource_packs.iter_mut() {
        if pack.contains('/') {
            continue;
        }
        let entry = format!("{OPTIONS_RESOURCE_PACK_PREFIX}{pack}");
        if available_packs.iter().any(|available| available == &entry) {
            *pack = entry;
        }
    }
}

pub(super) async fn global_options_content() -> Result<Option<String>> {
    let path = global_options_file_path()?;
    read_to_string_opt(&path).await
}

pub(super) async fn resolve_mc_version(project_name: &str) -> String {
    load_config_or_default(project_name)
        .await
        .map(|config| config.mc_version)
        .unwrap_or_default()
}

pub(super) async fn options_file_state(
    project_name: &str,
) -> Result<(PathBuf, Option<String>, bool)> {
    ensure_project_selected(project_name)?;
    let path = options_file_path(project_name)?;
    let content = read_to_string_opt(&path).await?;
    let version_ready = content
        .as_deref()
        .is_some_and(|content| parse_options_version(content).is_some());
    Ok((path, content, version_ready))
}
pub(super) async fn get_game_options_inner(project_name: &str) -> Result<GameOptionsData> {
    let (_, content, version_ready) = options_file_state(project_name).await?;
    let normalized_fov = uses_normalized_fov(&resolve_mc_version(project_name).await);
    let pending = if version_ready {
        None
    } else {
        read_pending_options(project_name).await?
    };
    let mut options = match pending {
        Some(pending) => pending,
        None => content
            .as_deref()
            .map(|c| parse_options(c, normalized_fov))
            .unwrap_or_default(),
    };
    let available_resource_packs = list_resource_packs(project_name).await?;
    normalize_resource_packs(&mut options.resource_packs, &available_resource_packs);
    let has_global = global_options_content().await?.is_some();

    Ok(GameOptionsData {
        options,
        version_ready,
        available_resource_packs,
        has_global,
    })
}
pub(super) async fn write_options_file(path: &PathBuf, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .await
            .with_context(|| format!("Не удалось создать папку {:?}", parent))?;
    }
    write_atomic(path, content.as_bytes())
        .await
        .with_context(|| format!("Не удалось записать {:?}", path))?;
    Ok(())
}
pub(super) async fn save_game_options_inner(
    project_name: &str,
    options: &GameOptions,
) -> Result<()> {
    let (path, content, version_ready) = options_file_state(project_name).await?;

    if !version_ready {
        write_pending_options(project_name, options).await?;
        log_info!(
            "[game-options] Настройки игры проекта {} сохранены до установки: применятся при установке игры",
            project_name
        );
        return Ok(());
    }

    let normalized_fov = uses_normalized_fov(&resolve_mc_version(project_name).await);
    let merged = merge_options(content.as_deref(), options, normalized_fov);
    write_options_file(&path, &merged).await?;

    log_info!(
        "[game-options] Настройки игры проекта {} сохранены",
        project_name
    );
    Ok(())
}
pub(super) async fn save_global_game_options_inner(options: &GameOptions) -> Result<()> {
    let result = async {
        let path = global_options_file_path()?;
        let content =
            serde_json::to_string_pretty(options).context("Не удалось сериализовать настройки")?;
        write_options_file(&path, &content).await?;

        log_info!("[game-options] Общие настройки игры сохранены");
        Ok(())
    }
    .await;

    LauncherError::classify(result, LauncherError::GameOptions)
}
pub(super) async fn import_global_game_options_inner() -> Result<Option<GameOptions>> {
    let content = global_options_content().await?;
    match content {
        Some(content) => {
            let options = LauncherError::classify(
                serde_json::from_str::<GameOptions>(&content)
                    .context("Повреждён файл общих настроек игры"),
                LauncherError::GameOptions,
            )?;
            Ok(Some(options))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        clear_pending_after_install, clear_pending_options, get_game_options_inner,
        import_global_game_options_inner, install_options_for_project, read_pending_options,
        save_game_options_inner, save_global_game_options_inner, write_options_file,
        write_pending_options, GameOptions, GLOBAL_OPTIONS_FILE, SETTINGS_DIR_NAME,
    };
    use crate::commands::game_options::install_game_options;
    use crate::test_support::{part_files_in, write_test_zip, LauncherDirGuard, TempDir};

    #[tokio::test]
    async fn global_options_save_then_import_roundtrip() {
        let guard = LauncherDirGuard::acquire("game_options_global_roundtrip").await;
        let options = GameOptions {
            fov: 105.0,
            ..GameOptions::default()
        };

        save_global_game_options_inner(&options)
            .await
            .expect("сохранение общих настроек");

        let path = guard
            .root()
            .join(SETTINGS_DIR_NAME)
            .join(GLOBAL_OPTIONS_FILE);
        assert!(
            path.exists(),
            "файл общих настроек должен создаваться: {}",
            path.display()
        );

        let imported = import_global_game_options_inner()
            .await
            .expect("чтение общих настроек")
            .expect("сохранённый файл должен импортироваться");
        assert_eq!(
            imported, options,
            "импорт должен возвращать сохранённые настройки"
        );
    }

    #[tokio::test]
    async fn global_options_import_without_file_returns_none() {
        let _guard = LauncherDirGuard::acquire("game_options_global_missing").await;

        let imported = import_global_game_options_inner()
            .await
            .expect("чтение общих настроек без файла");

        assert!(
            imported.is_none(),
            "без файла импорт должен возвращать None"
        );
    }

    #[tokio::test]
    async fn global_options_import_rejects_corrupt_file() {
        let guard = LauncherDirGuard::acquire("game_options_global_corrupt").await;
        let dir = guard.root().join(SETTINGS_DIR_NAME);
        std::fs::create_dir_all(&dir).expect("создание каталога настроек");
        std::fs::write(dir.join(GLOBAL_OPTIONS_FILE), "{ сломанный json")
            .expect("запись битого файла");

        let error = import_global_game_options_inner()
            .await
            .expect_err("битый файл общих настроек должен отклоняться");

        assert!(
            error
                .to_string()
                .contains("Повреждён файл общих настроек игры"),
            "ошибка должна объяснять проблему: {error}"
        );
    }

    #[tokio::test]
    async fn write_options_file_replaces_content_without_part() {
        let guard = LauncherDirGuard::acquire("game_options_atomic").await;
        let path = guard
            .root()
            .join("project")
            .join("Proj")
            .join("options.txt");

        write_options_file(&path, "fov:70\n")
            .await
            .expect("запись options.txt");
        assert_eq!(tokio::fs::read_to_string(&path).await.unwrap(), "fov:70\n");

        let part = path.with_extension("txt.part");
        tokio::fs::write(&part, "garbage")
            .await
            .expect("симуляция обрыва прошлой записи");

        write_options_file(&path, "fov:90\n")
            .await
            .expect("повторная запись options.txt");
        assert_eq!(tokio::fs::read_to_string(&path).await.unwrap(), "fov:90\n");
        assert_eq!(
            part_files_in(path.parent().expect("родительская директория")),
            vec![part],
            "успешная запись не должна оставлять своих .part — чужой убирает стартовая чистка"
        );
    }

    #[tokio::test]
    async fn get_game_options_rejects_empty_project_name() {
        let _guard = LauncherDirGuard::acquire("game_options_empty").await;

        let result = get_game_options_inner("").await;

        assert!(
            result.is_err(),
            "пустое имя проекта не должно читать options.txt из корня лаунчера"
        );
    }

    #[tokio::test]
    async fn get_game_options_rejects_unsafe_project_name() {
        let _guard = LauncherDirGuard::acquire("game_options_unsafe").await;

        for name in ["../evil", "/abs", "C:\\evil", "a/../b"] {
            assert!(
                get_game_options_inner(name).await.is_err(),
                "имя {name:?} должно отклоняться"
            );
        }
    }

    #[tokio::test]
    async fn save_game_options_rejects_unsafe_project_name() {
        let guard = LauncherDirGuard::acquire("game_options_save_unsafe").await;

        let result = save_game_options_inner("../evil", &super::GameOptions::default()).await;

        assert!(result.is_err(), "имя с обходом пути должно отклоняться");
        assert!(
            !guard.root().join("evil").exists(),
            "запись не должна выходить за пределы папки проекта"
        );
    }

    #[tokio::test]
    async fn get_game_options_allows_legitimate_name() {
        let _guard = LauncherDirGuard::acquire("game_options_legit").await;

        let data = get_game_options_inner("LegitProj")
            .await
            .expect("легитимное имя проекта должно работать");

        assert!(!data.version_ready);
        assert!(data.available_resource_packs.is_empty());
    }

    #[tokio::test]
    async fn resource_packs_include_directories_with_pack_mcmeta() {
        let guard = LauncherDirGuard::acquire("game_options_pack_dirs").await;
        let packs_dir = guard.project_dir("Cordelia").join("resourcepacks");
        std::fs::create_dir_all(packs_dir.join("folder-pack")).unwrap();
        std::fs::write(packs_dir.join("folder-pack/pack.mcmeta"), b"{}").unwrap();
        std::fs::create_dir_all(packs_dir.join("empty-dir")).unwrap();
        std::fs::write(packs_dir.join("zipped.zip"), b"PK").unwrap();

        let data = get_game_options_inner("Cordelia")
            .await
            .expect("список ресурс-паков");

        assert_eq!(
            data.available_resource_packs,
            vec![
                "file/folder-pack".to_string(),
                "file/zipped.zip".to_string(),
            ],
            "пак отдаётся в формате игры, папка без pack.mcmeta в список не попадает"
        );
    }

    #[test]
    fn normalize_resource_packs_moves_legacy_names_to_game_format() {
        let available = vec![
            "file/Faithful.zip".to_string(),
            "file/folder-pack".to_string(),
        ];
        let mut packs = vec![
            "Faithful.zip".to_string(),
            "folder-pack".to_string(),
            "file/AlreadyOk.zip".to_string(),
            "mod_resources".to_string(),
            "server/remote".to_string(),
        ];

        super::normalize_resource_packs(&mut packs, &available);

        assert_eq!(
            packs,
            vec![
                "file/Faithful.zip".to_string(),
                "file/folder-pack".to_string(),
                "file/AlreadyOk.zip".to_string(),
                "mod_resources".to_string(),
                "server/remote".to_string(),
            ],
            "легаси-имена локальных паков получают префикс, чужие идентификаторы не трогаются"
        );
    }

    #[tokio::test]
    async fn install_game_options_creates_file_with_version_and_settings() {
        let dir = TempDir::new("install_options_create");
        write_test_zip(
            &dir.0.join("1.16.5.jar"),
            &[("version.json", br#"{"world_version":2586}"#)],
        );
        let options = super::GameOptions {
            render_distance: 8,
            ..super::GameOptions::default()
        };

        install_game_options(&dir.0, "1.16.5", Some(&options))
            .await
            .expect("создание options.txt при установке");

        let created = std::fs::read_to_string(dir.0.join(super::OPTIONS_FILE)).unwrap();
        assert_eq!(created.lines().next(), Some("version:2586"));
        assert!(
            created.contains("renderDistance:8"),
            "настройки с фронта попадают в файл: {created}"
        );
        assert!(
            created.contains("narrator:0"),
            "нарратор выключается вместе с настройками: {created}"
        );
        assert!(
            created.contains("onboardAccessibility:false"),
            "приветственный экран нарратора не показывается: {created}"
        );
    }

    #[tokio::test]
    async fn install_game_options_repairs_version_and_keeps_foreign_keys() {
        let dir = TempDir::new("install_options_repair");
        write_test_zip(
            &dir.0.join("1.16.5.jar"),
            &[("version.json", br#"{"world_version":2586}"#)],
        );
        std::fs::write(
            dir.0.join(super::OPTIONS_FILE),
            "version:1.16.5\nmouseSensitivity:0.5\nnarrator:1\nfov:0.5\n",
        )
        .unwrap();

        install_game_options(&dir.0, "1.16.5", None)
            .await
            .expect("выравнивание options.txt при установке");

        let repaired = std::fs::read_to_string(dir.0.join(super::OPTIONS_FILE)).unwrap();
        assert_eq!(repaired.lines().next(), Some("version:2586"));
        assert!(repaired.contains("mouseSensitivity:0.5"));
        assert!(repaired.contains("fov:0.5"));
        assert!(
            repaired.contains("narrator:0"),
            "включённый нарратор выключается: {repaired}"
        );
        assert!(
            repaired.contains("onboardAccessibility:false"),
            "приветственный экран нарратора не показывается: {repaired}"
        );
        assert!(
            !repaired.contains("renderDistance"),
            "без настроек с фронта чужие ключи не дозаписываются"
        );
    }

    #[tokio::test]
    async fn install_game_options_skips_without_client_jar() {
        let dir = TempDir::new("install_options_no_jar");

        install_game_options(&dir.0, "1.16.5", Some(&super::GameOptions::default()))
            .await
            .expect("отсутствие jar не ломает установку");

        assert!(
            !dir.0.join(super::OPTIONS_FILE).exists(),
            "без data version файл не создаётся"
        );
    }

    #[tokio::test]
    async fn save_game_options_writes_pending_when_file_is_missing() {
        let guard = LauncherDirGuard::acquire("game_options_pending_save").await;
        let options = super::GameOptions {
            fov: 90.0,
            ..super::GameOptions::default()
        };

        save_game_options_inner("Cordelia", &options)
            .await
            .expect("сохранение до установки уходит в отложенное хранилище");

        assert!(
            !guard
                .project_dir("Cordelia")
                .join(super::OPTIONS_FILE)
                .exists(),
            "options.txt без валидного version не создаётся"
        );
        let pending = read_pending_options("Cordelia")
            .await
            .expect("чтение отложенных настроек")
            .expect("отложенные настройки записаны на диск");
        assert_eq!(pending.fov, 90.0);
    }

    #[tokio::test]
    async fn save_game_options_writes_pending_when_version_is_broken() {
        let guard = LauncherDirGuard::acquire("game_options_pending_broken").await;
        let path = guard.project_dir("Cordelia").join(super::OPTIONS_FILE);
        std::fs::create_dir_all(path.parent().expect("папка проекта")).unwrap();
        std::fs::write(&path, "version:1.16.5\nfov:0.5\n").unwrap();

        save_game_options_inner("Cordelia", &super::GameOptions::default())
            .await
            .expect("настройки уходят в отложенное хранилище");

        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "version:1.16.5\nfov:0.5\n",
            "файл без валидного version не изменяется"
        );
        assert!(
            read_pending_options("Cordelia")
                .await
                .expect("чтение отложенных настроек")
                .is_some(),
            "отложенные настройки записаны на диск"
        );
    }

    #[tokio::test]
    async fn get_game_options_returns_pending_when_version_is_not_ready() {
        let _guard = LauncherDirGuard::acquire("game_options_pending_load").await;
        let options = super::GameOptions {
            render_distance: 16,
            ..super::GameOptions::default()
        };
        save_game_options_inner("Cordelia", &options)
            .await
            .expect("запись отложенных настроек");

        let data = get_game_options_inner("Cordelia")
            .await
            .expect("загрузка настроек");

        assert!(!data.version_ready);
        assert_eq!(
            data.options.render_distance, 16,
            "отложенные настройки возвращаются вместо пустого файла"
        );
    }

    #[tokio::test]
    async fn get_game_options_prefers_file_when_version_is_ready() {
        let guard = LauncherDirGuard::acquire("game_options_pending_stale").await;
        let project_dir = guard.project_dir("Cordelia");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join(super::OPTIONS_FILE),
            "version:2586\nfov:0.5\n",
        )
        .unwrap();
        let stale = super::GameOptions {
            fov: 110.0,
            ..super::GameOptions::default()
        };
        write_pending_options("Cordelia", &stale)
            .await
            .expect("запись устаревших отложенных настроек");

        let data = get_game_options_inner("Cordelia")
            .await
            .expect("загрузка настроек");

        assert!(data.version_ready);
        assert_eq!(
            data.options.fov, 90.0,
            "настройки из файла побеждают устаревший pending"
        );
    }

    #[tokio::test]
    async fn read_pending_options_ignores_corrupt_file() {
        let guard = LauncherDirGuard::acquire("game_options_pending_corrupt").await;
        let project_dir = guard.project_dir("Cordelia");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(project_dir.join(super::PENDING_OPTIONS_FILE), "{ broken").unwrap();

        let pending = read_pending_options("Cordelia")
            .await
            .expect("повреждённый файл не ломает чтение");

        assert!(
            pending.is_none(),
            "повреждённый кэш трактуется как отсутствие"
        );
    }

    #[tokio::test]
    async fn clear_pending_options_removes_file_and_tolerates_missing() {
        let _guard = LauncherDirGuard::acquire("game_options_pending_clear").await;
        write_pending_options("Cordelia", &super::GameOptions::default())
            .await
            .expect("запись отложенных настроек");

        clear_pending_options("Cordelia")
            .await
            .expect("удаление отложенных настроек");
        assert!(read_pending_options("Cordelia")
            .await
            .expect("чтение после удаления")
            .is_none());

        clear_pending_options("Cordelia")
            .await
            .expect("повторное удаление без файла не даёт ошибку");
    }

    #[tokio::test]
    async fn install_options_for_project_prefers_explicit_options() {
        let _guard = LauncherDirGuard::acquire("game_options_install_explicit").await;
        let pending = super::GameOptions {
            fov: 110.0,
            ..super::GameOptions::default()
        };
        write_pending_options("Cordelia", &pending)
            .await
            .expect("запись отложенных настроек");

        let resolved =
            install_options_for_project("Cordelia", Some(&super::GameOptions::default()))
                .await
                .expect("выбор настроек установки");

        assert_eq!(
            resolved.expect("настройки переданы").fov,
            70.0,
            "явные настройки с фронта побеждают отложенные"
        );
    }

    #[tokio::test]
    async fn install_options_for_project_falls_back_to_pending() {
        let _guard = LauncherDirGuard::acquire("game_options_install_fallback").await;
        let pending = super::GameOptions {
            render_distance: 16,
            ..super::GameOptions::default()
        };
        write_pending_options("Cordelia", &pending)
            .await
            .expect("запись отложенных настроек");

        let resolved = install_options_for_project("Cordelia", None)
            .await
            .expect("выбор настроек установки");

        assert_eq!(
            resolved
                .expect("отложенные настройки подхвачены")
                .render_distance,
            16,
            "после перезапуска лаунчера отложенные настройки применяются при установке"
        );
    }

    #[tokio::test]
    async fn install_options_for_project_returns_none_without_pending() {
        let _guard = LauncherDirGuard::acquire("game_options_install_none").await;

        let resolved = install_options_for_project("Cordelia", None)
            .await
            .expect("выбор настроек установки");

        assert!(resolved.is_none());
    }

    #[tokio::test]
    async fn clear_pending_after_install_clears_when_file_ready() {
        let guard = LauncherDirGuard::acquire("game_options_clear_ready").await;
        let game_dir = guard.project_dir("Cordelia");
        std::fs::create_dir_all(&game_dir).unwrap();
        std::fs::write(game_dir.join(super::OPTIONS_FILE), "version:2586\n").unwrap();
        write_pending_options("Cordelia", &super::GameOptions::default())
            .await
            .expect("запись отложенных настроек");

        clear_pending_after_install("Cordelia", &game_dir)
            .await
            .expect("очистка после установки");

        assert!(
            read_pending_options("Cordelia")
                .await
                .expect("чтение после установки")
                .is_none(),
            "отложенные настройки уходят после успешной установки"
        );
    }

    #[tokio::test]
    async fn clear_pending_after_install_keeps_pending_without_file() {
        let guard = LauncherDirGuard::acquire("game_options_clear_not_ready").await;
        let game_dir = guard.project_dir("Cordelia");
        std::fs::create_dir_all(&game_dir).unwrap();
        write_pending_options("Cordelia", &super::GameOptions::default())
            .await
            .expect("запись отложенных настроек");

        clear_pending_after_install("Cordelia", &game_dir)
            .await
            .expect("очистка без выровненного файла");

        assert!(
            read_pending_options("Cordelia")
                .await
                .expect("чтение после установки")
                .is_some(),
            "без выровненного файла настройки ждут следующей попытки установки"
        );
    }

    #[tokio::test]
    async fn save_game_options_merges_into_file_created_by_game() {
        let guard = LauncherDirGuard::acquire("game_options_save_ready").await;
        let path = guard.project_dir("Cordelia").join(super::OPTIONS_FILE);
        std::fs::create_dir_all(path.parent().expect("папка проекта")).unwrap();
        std::fs::write(&path, "version:2586\nmouseSensitivity:0.5\n").unwrap();

        save_game_options_inner("Cordelia", &super::GameOptions::default())
            .await
            .expect("сохранение настроек в выровненный файл");

        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(
            saved.contains("version:2586"),
            "version сохраняется: {saved}"
        );
        assert!(
            saved.contains("mouseSensitivity:0.5"),
            "чужие ключи не трогаются: {saved}"
        );
        assert!(
            saved.contains("renderDistance:12"),
            "настройки лаунчера записаны: {saved}"
        );
    }
}
