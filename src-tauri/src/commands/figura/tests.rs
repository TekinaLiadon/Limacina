use super::{
    install_avatar_from_archive, install_avatar_from_archive_limited, list_avatars,
    parse_install_request, read_avatar, validated_avatar_name, AVATAR_META_FILE, AVATAR_MODEL_FILE,
};
use crate::test_support::{write_test_zip, LauncherDirGuard};
use crate::utils::errors::LauncherError;
use std::path::{Path, PathBuf};

const PROJECT: &str = "Cordelia";
const MODEL_WITH_TEXTURE: &str =
    r#"{"elements":[],"textures":[{"source":"data:image/png;base64,iVBORw0KGgo="}]}"#;
const AVATAR_META_JSON: &str = r#"{"name":"Hecate","authors":["tekina"]}"#;

fn avatars_root(guard: &LauncherDirGuard) -> PathBuf {
    guard.project_dir(PROJECT).join("figura").join("avatars")
}

async fn avatar_dir(guard: &LauncherDirGuard, name: &str) -> PathBuf {
    let dir = avatars_root(guard).join(name);
    tokio::fs::create_dir_all(&dir).await.unwrap();
    dir
}

async fn write_meta(dir: &Path, content: &str) {
    tokio::fs::write(dir.join(AVATAR_META_FILE), content)
        .await
        .unwrap();
}

async fn write_model(dir: &Path) {
    tokio::fs::write(dir.join(AVATAR_MODEL_FILE), b"{}")
        .await
        .unwrap();
}

async fn write_textured_model(dir: &Path) {
    tokio::fs::write(dir.join(AVATAR_MODEL_FILE), MODEL_WITH_TEXTURE)
        .await
        .unwrap();
}

fn archive_dir(guard: &LauncherDirGuard) -> PathBuf {
    guard.root().join("figura_archives")
}

async fn write_zip(
    guard: &LauncherDirGuard,
    file_name: &str,
    entries: &[(&str, &[u8])],
) -> PathBuf {
    let path = archive_dir(guard).join(file_name);
    write_test_zip(&path, entries);
    path
}

async fn write_avatar_zip(
    guard: &LauncherDirGuard,
    file_name: &str,
    wrapper: &str,
    with_model: bool,
) -> PathBuf {
    let model_path = format!("{wrapper}/{AVATAR_MODEL_FILE}");
    let meta_path = format!("{wrapper}/{AVATAR_META_FILE}");
    let mut entries: Vec<(&str, &[u8])> = vec![(&meta_path, AVATAR_META_JSON.as_bytes())];
    if with_model {
        entries.push((&model_path, b"{}"));
    }
    write_zip(guard, file_name, &entries).await
}

#[tokio::test]
async fn missing_directory_is_an_empty_list() {
    let _guard = LauncherDirGuard::acquire("figura_list_missing").await;

    let avatars = list_avatars(PROJECT)
        .await
        .expect("отсутствующий каталог это пустой список");

    assert!(avatars.is_empty());
}

#[tokio::test]
async fn empty_directory_is_an_empty_list() {
    let guard = LauncherDirGuard::acquire("figura_list_empty").await;
    tokio::fs::create_dir_all(avatars_root(&guard))
        .await
        .unwrap();

    let avatars = list_avatars(PROJECT).await.expect("пустой каталог");

    assert!(avatars.is_empty());
}

#[tokio::test]
async fn avatar_with_meta_is_listed_with_author() {
    let guard = LauncherDirGuard::acquire("figura_list_meta").await;
    let dir = avatar_dir(&guard, "Tekina").await;
    write_meta(
            &dir,
            r##"{"name":"Tekina","description":"Базовый скин","authors":["tekina"],"color":"#7a4b8f"}"##,
        )
        .await;
    write_model(&dir).await;

    let avatars = list_avatars(PROJECT).await.expect("каталог с аватаром");

    assert_eq!(avatars.len(), 1);
    assert_eq!(avatars[0].name, "Tekina");
    assert_eq!(avatars[0].authors, vec!["tekina".to_string()]);
    assert_eq!(avatars[0].description, "Базовый скин");
    assert!(avatars[0].has_model);
    assert!(!avatars[0].has_texture);
}

#[tokio::test]
async fn avatar_without_model_has_model_false() {
    let guard = LauncherDirGuard::acquire("figura_list_no_model").await;
    let dir = avatar_dir(&guard, "Empty").await;
    write_meta(&dir, r#"{"name":"Empty","authors":["a"]}"#).await;

    let avatars = list_avatars(PROJECT).await.expect("каталог с аватаром");

    assert_eq!(avatars.len(), 1);
    assert!(!avatars[0].has_model);
    let error = read_avatar(PROJECT, "Empty")
        .await
        .expect_err("без модели аватар не читается");
    assert!(
        error.to_string().contains(AVATAR_MODEL_FILE),
        "ошибка называет файл: {error}"
    );
}

#[tokio::test]
async fn avatar_with_embedded_texture_has_texture_true() {
    let guard = LauncherDirGuard::acquire("figura_list_texture").await;
    let dir = avatar_dir(&guard, "Tekina").await;
    write_meta(&dir, r#"{"name":"Tekina"}"#).await;
    write_textured_model(&dir).await;

    let avatars = list_avatars(PROJECT).await.expect("каталог с аватаром");

    assert!(avatars[0].has_model);
    assert!(avatars[0].has_texture);
}

#[tokio::test]
async fn avatar_without_embedded_texture_has_texture_false() {
    let guard = LauncherDirGuard::acquire("figura_list_plain_model").await;
    let dir = avatar_dir(&guard, "Tekina").await;
    write_meta(&dir, r#"{"name":"Tekina"}"#).await;
    write_model(&dir).await;

    let avatars = list_avatars(PROJECT).await.expect("каталог с аватаром");

    assert!(avatars[0].has_model);
    assert!(!avatars[0].has_texture);
}

#[tokio::test]
async fn corrupt_meta_keeps_avatar_listed() {
    let guard = LauncherDirGuard::acquire("figura_list_corrupt").await;
    let dir = avatar_dir(&guard, "Broken").await;
    write_meta(&dir, "{ это не json").await;
    write_model(&dir).await;

    let avatars = list_avatars(PROJECT)
        .await
        .expect("битый avatar.json не роняет список");

    assert_eq!(avatars.len(), 1);
    assert_eq!(avatars[0].name, "Broken");
    assert!(avatars[0].authors.is_empty());
    assert!(avatars[0].has_model);
}

#[tokio::test]
async fn plain_files_are_not_listed() {
    let guard = LauncherDirGuard::acquire("figura_list_files").await;
    let root = avatars_root(&guard);
    tokio::fs::create_dir_all(&root).await.unwrap();
    tokio::fs::write(root.join("notes.txt"), b"x")
        .await
        .unwrap();

    let avatars = list_avatars(PROJECT).await.expect("файлы не аватары");

    assert!(avatars.is_empty());
}

#[tokio::test]
async fn avatars_are_sorted_by_name() {
    let guard = LauncherDirGuard::acquire("figura_list_order").await;
    avatar_dir(&guard, "beta").await;
    avatar_dir(&guard, "alpha").await;

    let avatars = list_avatars(PROJECT).await.expect("сортировка имён");
    let names: Vec<&str> = avatars.iter().map(|entry| entry.name.as_str()).collect();

    assert_eq!(names, vec!["alpha", "beta"]);
}

#[tokio::test]
async fn read_avatar_returns_model_bytes_and_meta() {
    let guard = LauncherDirGuard::acquire("figura_read_ok").await;
    let dir = avatar_dir(&guard, "Tekina").await;
    write_meta(
        &dir,
        r##"{"name":"Tekina","description":"Описание","authors":["tekina"],"color":"#7a4b8f"}"##,
    )
    .await;
    tokio::fs::write(dir.join(AVATAR_MODEL_FILE), b"model-bytes")
        .await
        .unwrap();

    let data = read_avatar(PROJECT, "Tekina")
        .await
        .expect("чтение аватара");

    assert_eq!(data.name, "Tekina");
    assert_eq!(data.authors, vec!["tekina".to_string()]);
    assert_eq!(data.description, "Описание");
    assert_eq!(data.color.as_deref(), Some("#7a4b8f"));
    assert_eq!(data.model, b"model-bytes");
}

#[tokio::test]
async fn read_avatar_without_meta_falls_back_to_folder_name() {
    let guard = LauncherDirGuard::acquire("figura_read_no_meta").await;
    let dir = avatar_dir(&guard, "Tekina").await;
    write_model(&dir).await;

    let data = read_avatar(PROJECT, "Tekina")
        .await
        .expect("чтение без avatar.json");

    assert_eq!(data.name, "Tekina");
    assert!(data.authors.is_empty());
    assert!(data.color.is_none());
}

#[tokio::test]
async fn read_avatar_reports_corrupt_meta() {
    let guard = LauncherDirGuard::acquire("figura_read_corrupt_meta").await;
    let dir = avatar_dir(&guard, "Broken").await;
    write_meta(&dir, "{ это не json").await;
    write_model(&dir).await;

    let error = read_avatar(PROJECT, "Broken")
        .await
        .expect_err("битый avatar.json не отдаётся молча");

    assert!(
        error.to_string().contains(AVATAR_META_FILE),
        "ошибка называет файл: {error}"
    );
}

#[tokio::test]
async fn read_avatar_rejects_absolute_name() {
    let _guard = LauncherDirGuard::acquire("figura_read_abs").await;

    let error = read_avatar(PROJECT, "/etc/passwd")
        .await
        .expect_err("абсолютный путь отклоняется");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error}"
    );
}

#[tokio::test]
async fn read_avatar_rejects_parent_dir_name() {
    let _guard = LauncherDirGuard::acquire("figura_read_parent").await;

    let error = read_avatar(PROJECT, "../secret")
        .await
        .expect_err("выход из каталога отклоняется");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error}"
    );
}

#[test]
fn avatar_name_with_parent_dir_is_rejected() {
    assert!(validated_avatar_name("..").is_err());
    assert!(validated_avatar_name(".").is_err());
    assert!(validated_avatar_name("../secret").is_err());
    assert!(validated_avatar_name("nested/avatar").is_err());
    assert!(validated_avatar_name(r"nested\avatar").is_err());
    assert!(validated_avatar_name("/etc/passwd").is_err());
    assert!(validated_avatar_name(r"C:\avatars").is_err());
    assert!(validated_avatar_name("").is_err());
    assert!(validated_avatar_name("   ").is_err());
    assert_eq!(
        validated_avatar_name(" Tekina ").expect("имя папки допустимо"),
        "Tekina"
    );
}

#[test]
fn avatar_name_with_reserved_chars_is_rejected() {
    for name in ["a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b"] {
        assert!(
            validated_avatar_name(name).is_err(),
            "имя {name:?} должно отклоняться"
        );
    }
    assert!(
        validated_avatar_name(&"a".repeat(65)).is_err(),
        "имя длиннее 64 символов отклоняется"
    );
    assert_eq!(
        validated_avatar_name(&"a".repeat(64)).expect("имя на границе допустимо"),
        "a".repeat(64)
    );
    assert_eq!(
        validated_avatar_name("Геката").expect("кириллица допустима"),
        "Геката"
    );
}

#[tokio::test]
async fn install_extracts_archive_into_named_avatar_dir() {
    let guard = LauncherDirGuard::acquire("figura_install_ok").await;
    let archive = write_avatar_zip(&guard, "Hecate.zip", "Hecate", true).await;

    install_avatar_from_archive(PROJECT, "Hecate", &archive, false)
        .await
        .expect("установка аватара из архива");

    let target = avatars_root(&guard).join("Hecate");
    assert!(
        target.join(AVATAR_MODEL_FILE).exists(),
        "модель на месте установки"
    );
    assert!(
        target.join(AVATAR_META_FILE).exists(),
        "avatar.json на месте"
    );

    let avatars = list_avatars(PROJECT).await.expect("список после установки");
    assert_eq!(avatars.len(), 1);
    assert_eq!(avatars[0].name, "Hecate");
    assert!(avatars[0].has_model, "установленный аватар виден модели");
}

#[tokio::test]
async fn install_unwraps_single_wrapping_directory() {
    let guard = LauncherDirGuard::acquire("figura_install_wrap").await;
    let archive = write_avatar_zip(&guard, "Hecate.zip", "wrapped", true).await;

    install_avatar_from_archive(PROJECT, "Hecate", &archive, false)
        .await
        .expect("установка аватара с обёрточной папкой");

    let target = avatars_root(&guard).join("Hecate");
    assert!(
        target.join(AVATAR_MODEL_FILE).is_file(),
        "модель развёрнута из вложенной папки"
    );
    assert!(
        !target.join("wrapped").exists(),
        "обёрточная папка не остаётся внутри аватара"
    );
}

#[tokio::test]
async fn install_rejects_archive_without_model() {
    let guard = LauncherDirGuard::acquire("figura_install_nomodel").await;
    let archive = write_avatar_zip(&guard, "Broken.zip", "Broken", false).await;

    let error = install_avatar_from_archive(PROJECT, "Broken", &archive, false)
        .await
        .expect_err("архив без model.bbmodel отклоняется");

    assert!(
        error.to_string().contains(AVATAR_MODEL_FILE),
        "ошибка называет модель: {error}"
    );
    assert!(
        !avatars_root(&guard).join("Broken").exists(),
        "неудачная установка не оставляет каталог аватара"
    );
}

#[tokio::test]
async fn install_reports_existing_avatar_without_overwrite() {
    let guard = LauncherDirGuard::acquire("figura_install_exists").await;
    let existing = avatar_dir(&guard, "Hecate").await;
    tokio::fs::write(existing.join(AVATAR_MODEL_FILE), b"old-model")
        .await
        .unwrap();
    let archive = write_avatar_zip(&guard, "Hecate.zip", "Hecate", true).await;

    let error = install_avatar_from_archive(PROJECT, "Hecate", &archive, false)
        .await
        .expect_err("существующий аватар без замены");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::FiguraAvatarExists(_))
        ),
        "ожидается FiguraAvatarExists: {error}"
    );
    assert_eq!(
        tokio::fs::read(existing.join(AVATAR_MODEL_FILE))
            .await
            .unwrap(),
        b"old-model",
        "старый аватар не изменён"
    );
}

#[tokio::test]
async fn install_replaces_existing_avatar_with_overwrite() {
    let guard = LauncherDirGuard::acquire("figura_install_overwrite").await;
    let existing = avatar_dir(&guard, "Hecate").await;
    tokio::fs::write(existing.join(AVATAR_MODEL_FILE), b"old-model")
        .await
        .unwrap();
    tokio::fs::write(existing.join("stale.lua"), b"old-script")
        .await
        .unwrap();
    let archive = write_avatar_zip(&guard, "Hecate.zip", "Hecate", true).await;

    install_avatar_from_archive(PROJECT, "Hecate", &archive, true)
        .await
        .expect("замена существующего аватара");

    let model = tokio::fs::read(existing.join(AVATAR_MODEL_FILE))
        .await
        .unwrap();
    assert_ne!(model, b"old-model", "модель заменена");
    assert!(
        !existing.join("stale.lua").exists(),
        "файлы старого аватара удалены"
    );
    let mut entries = tokio::fs::read_dir(avatars_root(&guard)).await.unwrap();
    let mut leftovers: Vec<String> = Vec::new();
    while let Some(entry) = entries.next_entry().await.unwrap() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            leftovers.push(name);
        }
    }
    assert!(
        leftovers.is_empty(),
        "служебные каталоги убраны: {leftovers:?}"
    );
}

#[tokio::test]
async fn install_skips_traversal_entries() {
    let guard = LauncherDirGuard::acquire("figura_install_slip").await;
    let archive = write_zip(
        &guard,
        "Hecate.zip",
        &[("../evil.txt", b"evil"), (AVATAR_MODEL_FILE, b"{}")],
    )
    .await;

    install_avatar_from_archive(PROJECT, "Hecate", &archive, false)
        .await
        .expect("traversal-запись пропускается");

    let escaped = avatars_root(&guard).join("evil.txt");
    assert!(!escaped.exists(), "запись с .. не выходит из каталога");
    assert!(
        !guard.project_dir(PROJECT).join("evil.txt").exists(),
        "запись с .. не поднимается выше figura"
    );
}

#[tokio::test]
async fn install_rejects_oversized_archive() {
    let guard = LauncherDirGuard::acquire("figura_install_big").await;
    let archive = write_avatar_zip(&guard, "Big.zip", "Big", true).await;

    let error = install_avatar_from_archive_limited(PROJECT, "Big", &archive, false, 16)
        .await
        .expect_err("превышение лимита распаковки");

    assert!(
        error.to_string().contains("лимит") || error.to_string().contains("распаковать"),
        "ошибка объясняет лимит: {error}"
    );
    assert!(
        !avatars_root(&guard).join("Big").exists(),
        "неудачная установка не оставляет каталог"
    );
}

#[tokio::test]
async fn install_rejects_invalid_avatar_name() {
    let guard = LauncherDirGuard::acquire("figura_install_badname").await;
    let archive = write_avatar_zip(&guard, "Hecate.zip", "Hecate", true).await;

    let error = install_avatar_from_archive(PROJECT, "../secret", &archive, false)
        .await
        .expect_err("недопустимое имя аватара");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error}"
    );
}

#[tokio::test]
async fn install_keeps_service_dirs_out_of_the_list() {
    let guard = LauncherDirGuard::acquire("figura_install_service").await;
    tokio::fs::create_dir_all(avatars_root(&guard).join(".staging"))
        .await
        .unwrap();

    let avatars = list_avatars(PROJECT)
        .await
        .expect("служебный каталог не аватар");

    assert!(avatars.is_empty(), "скрытые каталоги не попадают в список");
}

#[tokio::test]
async fn read_figura_archive_rejects_unapproved_path() {
    let dir = crate::test_support::TempDir::new("read_figura_unapproved");
    let path = dir.0.join("Hecate.zip");
    std::fs::write(&path, b"zip").expect("файл-заглушка");

    let error = super::read_figura_archive(path.to_string_lossy().into_owned())
        .await
        .err()
        .expect("путь вне разрешённых каталогов должен отклоняться");

    assert_eq!(
        error.code, "invalid_input",
        "ожидается InvalidInput: {error:?}"
    );
}

fn install_request_headers(
    project: &str,
    name: &str,
    overwrite: Option<&str>,
) -> tauri::http::HeaderMap {
    let mut headers = tauri::http::HeaderMap::new();
    headers.insert("Project-Name", project.parse().expect("заголовок проекта"));
    headers.insert("Avatar-Name", name.parse().expect("заголовок аватара"));
    if let Some(overwrite) = overwrite {
        headers.insert(
            "Avatar-Overwrite",
            overwrite.parse().expect("заголовок замены"),
        );
    }
    headers
}

#[test]
fn parse_install_request_reads_headers_and_overwrite_flag() {
    let headers = install_request_headers(
        "Cordelia",
        "%D0%93%D0%B5%D0%BA%D0%B0%D1%82%D0%B0",
        Some("true"),
    );
    let body = tauri::ipc::InvokeBody::Raw(vec![1, 2, 3]);

    let (project, name, overwrite, data) =
        parse_install_request(&headers, &body).expect("разбор запроса установки");

    assert_eq!(project, "Cordelia");
    assert_eq!(name, "Геката");
    assert!(overwrite);
    assert_eq!(data, vec![1, 2, 3]);
}

#[test]
fn parse_install_request_defaults_overwrite_to_false() {
    let body = tauri::ipc::InvokeBody::Raw(Vec::new());

    let absent = install_request_headers("Cordelia", "Hecate", None);
    let (_, _, overwrite, _) =
        parse_install_request(&absent, &body).expect("запрос без заголовка замены");
    assert!(!overwrite);

    let explicit = install_request_headers("Cordelia", "Hecate", Some("false"));
    let (_, _, overwrite, _) =
        parse_install_request(&explicit, &body).expect("запрос с отключённой заменой");
    assert!(!overwrite);
}

#[test]
fn parse_install_request_rejects_invalid_overwrite_header() {
    let headers = install_request_headers("Cordelia", "Hecate", Some("maybe"));
    let body = tauri::ipc::InvokeBody::Raw(Vec::new());

    let error = parse_install_request(&headers, &body).expect_err("некорректное значение замены");

    assert!(
        error.to_string().contains("Avatar-Overwrite"),
        "ошибка называет заголовок: {error}"
    );
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error}"
    );
}

#[test]
fn parse_install_request_rejects_json_body() {
    let headers = install_request_headers("Cordelia", "Hecate", None);
    let body = tauri::ipc::InvokeBody::Json(serde_json::json!({ "data": [1, 2, 3] }));

    let error = parse_install_request(&headers, &body).expect_err("JSON-тело отклоняется");

    assert!(
        error.to_string().contains("бинарным телом"),
        "ошибка объясняет формат тела: {error}"
    );
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error}"
    );
}
