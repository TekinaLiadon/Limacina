use super::*;
use crate::test_support::TempDir;
use serde::ser::Error as _;
use serde::{Serialize, Serializer};
use std::path::{Path, PathBuf};

struct BrokenValue;

impl Serialize for BrokenValue {
    fn serialize<S>(&self, _serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        Err(S::Error::custom("broken"))
    }
}

fn blocked_parent_path(tag: &str) -> (TempDir, PathBuf, PathBuf) {
    let dir = TempDir::new(tag);
    let blocked = dir.0.join("blocked");
    std::fs::write(&blocked, b"not a directory").expect("файл-заглушка");
    let path = blocked.join("child.json");
    (dir, blocked, path)
}

fn assert_parent_error(error: anyhow::Error, phrase: &str, blocked: &Path) {
    let text = error.to_string();
    assert!(text.contains(phrase), "текст: {text}");
    assert!(text.contains(&format!("{blocked:?}")), "текст: {text}");
}

#[tokio::test]
async fn ensure_parent_dir_creates_missing_parent_directories() {
    let dir = TempDir::new("fs_ops_parent");
    let path = dir.0.join("nested").join("deeper").join("file.json");

    ensure_parent_dir(&path)
        .await
        .expect("создание родителей файла");

    assert!(path.parent().expect("родитель пути").is_dir());
    assert!(!path.exists(), "сам файл не должен создаваться");
}

#[tokio::test]
async fn ensure_parent_dir_without_parent_is_ok() {
    ensure_parent_dir(Path::new(""))
        .await
        .expect("пустой путь допустим");
    ensure_parent_dir(Path::new("/"))
        .await
        .expect("корень без родителя допустим");
    ensure_parent_dir(Path::new("standalone.json"))
        .await
        .expect("относительный файл допустим");
}

#[tokio::test]
async fn ensure_parent_dir_fails_when_parent_is_file() {
    let (_dir, blocked, path) = blocked_parent_path("fs_ops_parent_file");

    let error = ensure_parent_dir(&path)
        .await
        .expect_err("родитель-файл должен давать ошибку");

    assert_parent_error(error, "Не удалось создать каталог", &blocked);
}

#[tokio::test]
async fn ensure_parent_dir_with_keeps_custom_noun_in_error() {
    let (_dir, blocked, path) = blocked_parent_path("fs_ops_parent_file_named");

    let error = ensure_parent_dir_with(&path, "папку")
        .await
        .expect_err("родитель-файл должен давать ошибку");

    assert_parent_error(error, "Не удалось создать папку", &blocked);
}

#[test]
fn ensure_parent_dir_sync_creates_missing_parent_directories() {
    let dir = TempDir::new("fs_ops_sync_parent");
    let path = dir.0.join("a").join("b").join("file.json");

    ensure_parent_dir_sync(&path).expect("синхронное создание родителей");

    assert!(path.parent().expect("родитель пути").is_dir());
    assert!(!path.exists(), "сам файл не должен создаваться");
}

#[test]
fn ensure_parent_dir_sync_without_parent_is_ok() {
    ensure_parent_dir_sync(Path::new("")).expect("пустой путь допустим");
    ensure_parent_dir_sync(Path::new("/")).expect("корень без родителя допустим");
    ensure_parent_dir_sync(Path::new("standalone.json")).expect("относительный файл допустим");
}

#[test]
fn ensure_parent_dir_sync_fails_when_parent_is_file() {
    let (_dir, blocked, path) = blocked_parent_path("fs_ops_sync_parent_file");

    let error = ensure_parent_dir_sync(&path).expect_err("родитель-файл должен давать ошибку");

    assert_parent_error(error, "Не удалось создать каталог", &blocked);
}

#[tokio::test]
async fn write_json_atomic_creates_parent_and_writes_pretty_json() {
    let dir = TempDir::new("fs_ops_json_pretty");
    let path = dir.0.join("nested").join("value.json");
    let value = serde_json::json!({"model": "slim", "parts": [1, 2]});

    write_json_atomic(&path, &value, true, "тестовый манифест")
        .await
        .expect("запись pretty JSON");

    assert!(path.parent().expect("родитель").is_dir());
    let content = std::fs::read_to_string(&path).expect("чтение записанного файла");
    assert_eq!(content, serde_json::to_string_pretty(&value).unwrap());
}

#[tokio::test]
async fn write_json_atomic_writes_compact_json_when_not_pretty() {
    let dir = TempDir::new("fs_ops_json_compact");
    let path = dir.0.join("journal.json");
    let value = serde_json::json!({"completed": ["install.java", "install.files"]});

    write_json_atomic(&path, &value, false, "журнал установки")
        .await
        .expect("запись компактного JSON");

    let content = std::fs::read_to_string(&path).expect("чтение записанного файла");
    assert_eq!(content, value.to_string());
    assert!(!content.contains('\n'), "компактный JSON без переносов");
}

#[tokio::test]
async fn write_json_atomic_broken_serialization_leaves_no_file() {
    let dir = TempDir::new("fs_ops_json_broken");
    let path = dir.0.join("broken.json");

    let error = write_json_atomic(&path, &BrokenValue, true, "сломанный файл")
        .await
        .expect_err("ошибка сериализации должна возвращаться");

    assert!(
        error
            .to_string()
            .contains("Не удалось сериализовать сломанный файл"),
        "текст: {error}"
    );
    assert!(
        !path.exists(),
        "файл не должен появиться при ошибке сериализации"
    );
}

#[tokio::test]
async fn write_json_atomic_reports_parent_creation_failure() {
    let (_dir, _blocked, path) = blocked_parent_path("fs_ops_json_parent_file");

    let error = write_json_atomic(&path, &serde_json::json!({"a": 1}), true, "тест")
        .await
        .expect_err("родитель-файл должен давать ошибку");

    assert!(
        error.to_string().contains("Не удалось создать каталог"),
        "текст: {error}"
    );
}

#[tokio::test]
async fn write_json_atomic_reports_write_failure_with_what_and_path() {
    let dir = TempDir::new("fs_ops_json_write_fail");
    let path = dir.0.join("taken.json");
    std::fs::create_dir(&path).expect("каталог на месте файла");

    let error = write_json_atomic(&path, &serde_json::json!({"a": 1}), true, "манифест тестов")
        .await
        .expect_err("запись поверх каталога должна падать");

    let text = error.to_string();
    assert!(
        text.contains("Не удалось записать манифест тестов"),
        "текст: {text}"
    );
    assert!(text.contains(&format!("{path:?}")), "текст: {text}");
}

#[tokio::test]
async fn remove_file_if_exists_removes_file_and_tolerates_missing() {
    let dir = TempDir::new("fs_ops_remove_file");
    let path = dir.0.join("file.txt");
    std::fs::write(&path, b"data").expect("запись файла");

    remove_file_if_exists(&path)
        .await
        .expect("удаление существующего файла");

    assert!(!path.exists(), "файл должен быть удалён");
    remove_file_if_exists(&path)
        .await
        .expect("отсутствующий файл не должен давать ошибку");
}

#[tokio::test]
async fn remove_file_if_exists_reports_directory_in_place_of_file() {
    let dir = TempDir::new("fs_ops_remove_file_dir");
    let path = dir.0.join("dir");
    std::fs::create_dir(&path).expect("каталог на месте файла");

    let error = remove_file_if_exists(&path)
        .await
        .expect_err("каталог вместо файла должен давать ошибку");

    assert!(!is_not_found_error(&error), "текст: {error}");
    assert!(path.is_dir(), "каталог не должен удаляться");
}

#[tokio::test]
async fn remove_dir_if_exists_removes_tree_and_tolerates_missing() {
    let dir = TempDir::new("fs_ops_remove_dir");
    let path = dir.0.join("tree");
    std::fs::create_dir_all(path.join("nested")).expect("вложенный каталог");
    std::fs::write(path.join("nested").join("file.txt"), b"data").expect("файл в дереве");

    remove_dir_if_exists(&path)
        .await
        .expect("удаление дерева каталогов");

    assert!(
        !path.exists(),
        "каталог должен быть удалён вместе с содержимым"
    );
    remove_dir_if_exists(&path)
        .await
        .expect("отсутствующий каталог не должен давать ошибку");
}

#[tokio::test]
async fn remove_dir_if_exists_reports_file_in_place_of_dir() {
    let dir = TempDir::new("fs_ops_remove_dir_file");
    let path = dir.0.join("file.txt");
    std::fs::write(&path, b"data").expect("файл на месте каталога");

    let error = remove_dir_if_exists(&path)
        .await
        .expect_err("файл вместо каталога должен давать ошибку");

    assert!(!is_not_found_error(&error), "текст: {error}");
    assert!(path.is_file(), "файл не должен удаляться");
}

#[tokio::test]
async fn remove_file_best_effort_removes_file_and_ignores_missing() {
    let dir = TempDir::new("fs_ops_best_effort");
    let path = dir.0.join("file.txt");
    std::fs::write(&path, b"data").expect("запись файла");

    remove_file_best_effort(&path, "Не удалось удалить тестовый файл").await;
    assert!(!path.exists(), "файл должен быть удалён");

    remove_file_best_effort(&path, "Не удалось удалить тестовый файл").await;
    assert!(
        !path.exists(),
        "отсутствие файла не должно менять состояние"
    );
}

#[tokio::test]
async fn remove_file_best_effort_keeps_directory_on_failure() {
    let dir = TempDir::new("fs_ops_best_effort_dir");
    let path = dir.0.join("dir");
    std::fs::create_dir(&path).expect("каталог на месте файла");

    remove_file_best_effort(&path, "Не удалось удалить тестовый файл").await;

    assert!(
        path.is_dir(),
        "best-effort удаление файла не трогает каталог"
    );
}

fn sorted_names(entries: &[tokio::fs::DirEntry]) -> Vec<String> {
    let mut names: Vec<String> = entries
        .iter()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn list_dir_entries_returns_all_entries() {
    let dir = TempDir::new("fs_ops_list");
    std::fs::create_dir_all(dir.0.join("sub")).expect("подкаталог");
    std::fs::write(dir.0.join("a.txt"), b"a").expect("файл a");
    std::fs::write(dir.0.join("b.txt"), b"b").expect("файл b");

    let entries = list_dir_entries(&dir.0).await.expect("список каталога");

    assert_eq!(sorted_names(&entries), vec!["a.txt", "b.txt", "sub"]);
}

#[tokio::test]
async fn list_dir_entries_reports_missing_directory() {
    let dir = TempDir::new("fs_ops_list_missing");
    let missing = dir.0.join("absent");

    let error = list_dir_entries(&missing)
        .await
        .expect_err("отсутствующий каталог должен давать ошибку");

    assert!(is_not_found_error(&error), "текст: {error}");
}

#[tokio::test]
async fn list_dir_entries_reports_file_as_directory() {
    let dir = TempDir::new("fs_ops_list_file");
    let path = dir.0.join("file.txt");
    std::fs::write(&path, b"a").expect("файл");

    let error = list_dir_entries(&path)
        .await
        .expect_err("файл вместо каталога должен давать ошибку");

    assert!(!is_not_found_error(&error), "текст: {error}");
}

#[tokio::test]
async fn list_dir_entries_recursive_collects_files_from_nested_dirs() {
    let dir = TempDir::new("fs_ops_recursive");
    std::fs::create_dir_all(dir.0.join("a").join("b").join("empty")).expect("вложенные каталоги");
    std::fs::write(dir.0.join("root.txt"), b"root").expect("файл в корне");
    std::fs::write(dir.0.join("a").join("one.txt"), b"one").expect("файл уровня a");
    std::fs::write(dir.0.join("a").join("b").join("two.txt"), b"two").expect("файл уровня b");

    let entries = list_dir_entries_recursive(&dir.0)
        .await
        .expect("рекурсивный список файлов");

    let mut paths: Vec<String> = entries
        .iter()
        .map(|entry| {
            entry
                .path()
                .strip_prefix(&dir.0)
                .expect("путь внутри каталога")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    paths.sort();
    assert_eq!(paths, vec!["a/b/two.txt", "a/one.txt", "root.txt"]);
    assert!(
        entries.iter().all(|entry| entry.path().is_file()),
        "рекурсивный список содержит только файлы"
    );
}

#[tokio::test]
async fn list_dir_entries_recursive_missing_root_is_empty() {
    let dir = TempDir::new("fs_ops_recursive_missing");

    let entries = list_dir_entries_recursive(&dir.0.join("absent"))
        .await
        .expect("отсутствующий корень даёт пустой список");

    assert!(entries.is_empty());
}

#[tokio::test]
async fn list_dir_entries_recursive_empty_dirs_give_empty_list() {
    let dir = TempDir::new("fs_ops_recursive_empty");
    std::fs::create_dir_all(dir.0.join("empty").join("nested")).expect("пустые каталоги");

    let entries = list_dir_entries_recursive(&dir.0)
        .await
        .expect("пустое дерево");

    assert!(entries.is_empty());
}

#[tokio::test]
async fn list_dir_entries_recursive_reports_file_as_directory() {
    let dir = TempDir::new("fs_ops_recursive_file");
    let path = dir.0.join("file.txt");
    std::fs::write(&path, b"a").expect("файл");

    let error = list_dir_entries_recursive(&path)
        .await
        .expect_err("файл вместо каталога должен давать ошибку");

    assert!(!is_not_found_error(&error), "текст: {error}");
}

#[cfg(unix)]
#[tokio::test]
async fn list_dir_entries_recursive_skips_symlinks() {
    let dir = TempDir::new("fs_ops_recursive_symlink");
    let target = dir.0.join("target.txt");
    std::fs::write(&target, b"a").expect("целевой файл");
    let link = dir.0.join("link.txt");
    std::os::unix::fs::symlink(&target, &link).expect("символическая ссылка");

    let entries = list_dir_entries_recursive(&dir.0)
        .await
        .expect("рекурсивный список");

    assert_eq!(sorted_names(&entries), vec!["target.txt"]);
}

#[tokio::test]
async fn is_not_found_error_checks_the_whole_chain() {
    let dir = TempDir::new("fs_ops_not_found");
    let error = list_dir_entries(&dir.0.join("absent"))
        .await
        .expect_err("отсутствующий каталог");

    assert!(is_not_found_error(&error));
    assert!(is_not_found_error(
        &error.context("Не удалось прочитать каталог")
    ));
    assert!(!is_not_found_error(&anyhow::anyhow!("другая ошибка")));
}
