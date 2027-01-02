use super::{
    delete_credential, delete_fallback, find_credential, find_credential_from_source,
    load_fallback, purge_credential_key, save_credential, save_fallback, test_keyring_contains,
    to_hex, xor_crypt, EntryScheme, SecretUnavailableGuard,
};
use crate::test_support::LauncherDirGuard;
use crate::utils::download_file::write_atomic_sync;

fn store_path(dir: &LauncherDirGuard) -> std::path::PathBuf {
    dir.root().join("credentials.json")
}

fn read_store(dir: &LauncherDirGuard) -> String {
    std::fs::read_to_string(store_path(dir)).expect("файл хранилища создан")
}

fn write_store(dir: &LauncherDirGuard, content: &str) {
    write_atomic_sync(&store_path(dir), content.as_bytes()).unwrap();
}

#[cfg(unix)]
fn file_mode(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .expect("файл хранилища")
        .permissions()
        .mode()
}

#[tokio::test]
async fn credentials_are_found_by_normalized_username() {
    let _dir = LauncherDirGuard::acquire("credentials_username_normalization").await;

    save_credential("Cordelia", "Steve", "refresh_token", "token-normalized")
        .await
        .expect("сохранение credentials");

    for username in ["steve", "STEVE", "  Steve  "] {
        assert_eq!(
            find_credential("Cordelia", username, "refresh_token")
                .await
                .expect("чтение credentials"),
            Some("token-normalized".to_string()),
            "ник \"{username}\" должен находить запись"
        );
    }
}

#[cfg(windows)]
#[tokio::test]
async fn save_credential_survives_legacy_case_cleanup() {
    let _dir = LauncherDirGuard::acquire("credentials_case_cleanup").await;

    save_credential("Cordelia", "Tereya", "refresh_token", "tok-case")
        .await
        .expect("сохранение credentials");

    assert_eq!(
            find_credential("Cordelia", "Tereya", "refresh_token")
                .await
                .expect("чтение credentials"),
            Some("tok-case".to_string()),
            "таргеты keyring на Windows регистронезависимы: legacy-очистка не должна удалять свежую запись"
        );
}

#[tokio::test]
async fn legacy_case_entry_is_migrated_to_normalized_key() {
    let _dir = LauncherDirGuard::acquire("credentials_username_migration").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "legacy-token")
        .expect("сохранение legacy-записи");

    assert_eq!(
        find_credential("Cordelia", "Steve", "refresh_token")
            .await
            .expect("чтение legacy-записи"),
        Some("legacy-token".to_string())
    );
    assert!(
        test_keyring_contains("Cordelia_steve_refresh_token"),
        "запись должна переехать под нормализованный ключ"
    );
    assert!(
        load_fallback("Cordelia", "Steve", "refresh_token").is_err(),
        "legacy-запись должна удаляться после переноса"
    );
    assert_eq!(
        find_credential("Cordelia", "STEVE", "refresh_token")
            .await
            .expect("чтение после переноса"),
        Some("legacy-token".to_string()),
        "после переноса регистр ника не должен влиять на чтение"
    );
}

fn foreign_key_store_entry(key_name: &str) -> String {
    let obfuscated = to_hex(&xor_crypt(b"foreign-key-ciphertext", &[0xA5; 8]));
    format!(
        "{{\"username\":\"{key_name}\",\"obfuscated\":\"{obfuscated}\",\"scheme\":\"xor_secret\"}}"
    )
}

#[tokio::test]
async fn unreadable_canonical_fallback_does_not_block_legacy_keyring_entry() {
    let _dir = LauncherDirGuard::acquire("credentials_fallback_error_keyring").await;

    write_store(
        &_dir,
        &format!(
            "{{\"entries\":[{}]}}",
            foreign_key_store_entry("Cordelia_steve_refresh_token")
        ),
    );
    super::test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(
            super::stub_key("Cordelia_Steve_refresh_token"),
            "legacy-token".to_string(),
        );

    assert_eq!(
        find_credential("Cordelia", "Steve", "refresh_token")
            .await
            .expect("сбой канонической fallback-записи не должен прерывать поиск"),
        Some("legacy-token".to_string()),
        "валидный legacy-keyring должен находиться"
    );
    assert!(
        test_keyring_contains("Cordelia_steve_refresh_token"),
        "найденная legacy-запись должна переехать под нормализованный ключ"
    );
}

#[tokio::test]
async fn unreadable_canonical_fallback_does_not_block_legacy_fallback_entry() {
    let dir = LauncherDirGuard::acquire("credentials_fallback_error_legacy_fallback").await;

    write_store(
        &dir,
        &format!(
            "{{\"entries\":[{}]}}",
            foreign_key_store_entry("Cordelia_steve_refresh_token")
        ),
    );
    save_fallback("Cordelia", "Steve", "refresh_token", "legacy-token")
        .expect("сохранение legacy fallback-записи");

    assert_eq!(
        find_credential("Cordelia", "Steve", "refresh_token")
            .await
            .expect("сбой канонической fallback-записи не должен прерывать поиск"),
        Some("legacy-token".to_string()),
        "валидная legacy fallback-запись должна находиться"
    );
}

#[tokio::test]
async fn unreadable_fallback_error_is_returned_when_nothing_found() {
    let dir = LauncherDirGuard::acquire("credentials_fallback_error_summary").await;

    write_store(
        &dir,
        &format!(
            "{{\"entries\":[{}]}}",
            foreign_key_store_entry("Cordelia_steve_refresh_token")
        ),
    );

    let error = find_credential("Cordelia", "Steve", "refresh_token")
        .await
        .expect_err("сбой fallback при отсутствии записей — ошибка хранилища");

    assert!(
        error
            .to_string()
            .contains("Не удалось прочитать сохранённые учётные данные"),
        "ожидается сводная ошибка хранилища: {error}"
    );
}

#[tokio::test]
async fn keyring_path_in_tests_never_writes_fallback_file() {
    let dir = LauncherDirGuard::acquire("credentials_test_keyring").await;

    save_credential("Cordelia", "Steve", "refresh_token", "token")
        .await
        .expect("сохранение в тестовый keyring");

    assert!(test_keyring_contains("Cordelia_steve_refresh_token"));
    assert!(
        !dir.root().join("credentials.json").exists(),
        "keyring-путь не должен создавать fallback-файл"
    );
}

#[tokio::test]
async fn delete_credential_removes_normalized_and_legacy_entries() {
    let _dir = LauncherDirGuard::acquire("credentials_delete_all_keys").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "legacy").expect("legacy-запись");
    save_credential("Cordelia", "STEVE", "refresh_token", "canonical")
        .await
        .expect("canonical-запись");

    delete_credential("Cordelia", "Steve", "refresh_token")
        .await
        .expect("удаление credentials");

    assert_eq!(
        find_credential("Cordelia", "Steve", "refresh_token")
            .await
            .expect("чтение после удаления"),
        None
    );
    assert!(
        load_fallback("Cordelia", "Steve", "refresh_token").is_err(),
        "legacy-запись должна быть удалена"
    );
}

#[tokio::test]
async fn save_credential_cleans_legacy_case_entries() {
    let _dir = LauncherDirGuard::acquire("credentials_save_cleans_legacy").await;
    let canonical = "Cordelia_steve_refresh_token";
    let legacy = "Cordelia_STEVE_refresh_token";

    save_fallback("Cordelia", "STEVE", "refresh_token", "legacy-fallback")
        .expect("legacy fallback-запись");
    #[cfg(not(windows))]
    super::test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(super::stub_key(legacy), "legacy-keyring".to_string());

    save_credential("Cordelia", "STEVE", "refresh_token", "fresh")
        .await
        .expect("сохранение с очисткой legacy-записей");

    assert!(test_keyring_contains(canonical));
    assert_eq!(
        find_credential("Cordelia", "steve", "refresh_token")
            .await
            .expect("чтение после сохранения"),
        Some("fresh".to_string())
    );
    #[cfg(not(windows))]
    assert!(
        !test_keyring_contains(legacy),
        "legacy-ключ должен удаляться из keyring"
    );
    assert!(
        load_fallback("Cordelia", "STEVE", "refresh_token").is_err(),
        "legacy-запись fallback должна удаляться"
    );
}

#[tokio::test]
async fn fallback_roundtrip_without_keyring() {
    let dir = LauncherDirGuard::acquire("credentials_fallback").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "jwt-secret")
        .expect("сохранение в fallback-хранилище");

    assert_eq!(
        load_fallback("Cordelia", "Steve", "refresh_token").expect("чтение из fallback-хранилища"),
        "jwt-secret"
    );

    let stored = read_store(&dir);
    assert!(
        !stored.contains("jwt-secret"),
        "значение должно храниться обфусцированным"
    );
    assert!(
        stored.contains("Steve_refresh_token"),
        "ключ записи должен присутствовать в хранилище"
    );
    assert!(
        stored.contains("\"scheme\": \"xor_secret\""),
        "запись должна помечать схему шифрования: {stored}"
    );
}

#[tokio::test]
async fn fallback_isolates_projects_and_users() {
    let _dir = LauncherDirGuard::acquire("credentials_isolation").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "token-a").unwrap();
    save_fallback("Cordelia", "Alex", "refresh_token", "token-b").unwrap();
    save_fallback("Other", "Steve", "refresh_token", "token-c").unwrap();

    assert_eq!(
        load_fallback("Cordelia", "Steve", "refresh_token").unwrap(),
        "token-a"
    );
    assert_eq!(
        load_fallback("Cordelia", "Alex", "refresh_token").unwrap(),
        "token-b"
    );
    assert_eq!(
        load_fallback("Other", "Steve", "refresh_token").unwrap(),
        "token-c"
    );
}

#[tokio::test]
async fn fallback_overwrites_previous_value_for_same_key() {
    let _dir = LauncherDirGuard::acquire("credentials_overwrite").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "old").unwrap();
    save_fallback("Cordelia", "Steve", "refresh_token", "new").unwrap();

    assert_eq!(
        load_fallback("Cordelia", "Steve", "refresh_token").unwrap(),
        "new"
    );
}

#[tokio::test]
async fn fallback_delete_removes_only_matching_entry() {
    let _dir = LauncherDirGuard::acquire("credentials_delete").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "token-a").unwrap();
    save_fallback("Cordelia", "Alex", "refresh_token", "token-b").unwrap();

    delete_fallback("Cordelia", "Steve", "refresh_token").unwrap();

    assert!(
        load_fallback("Cordelia", "Steve", "refresh_token").is_err(),
        "удалённая запись не должна читаться"
    );
    assert_eq!(
        load_fallback("Cordelia", "Alex", "refresh_token").unwrap(),
        "token-b"
    );
}

#[tokio::test]
async fn fallback_delete_succeeds_without_store_file() {
    let _dir = LauncherDirGuard::acquire("credentials_delete_missing").await;

    delete_fallback("Cordelia", "Steve", "refresh_token")
        .expect("удаление при отсутствии хранилища не ошибка");
}

#[tokio::test]
async fn fallback_missing_entry_is_error() {
    let _dir = LauncherDirGuard::acquire("credentials_missing_entry").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "token").unwrap();

    assert!(
        load_fallback("Cordelia", "Steve", "uuid").is_err(),
        "отсутствующая запись должна давать ошибку"
    );
}

#[tokio::test]
async fn fallback_concurrent_saves_keep_all_entries() {
    let dir = LauncherDirGuard::acquire("credentials_concurrent").await;

    let mut handles = Vec::new();
    for i in 0..40 {
        handles.push(tokio::task::spawn_blocking(move || {
            save_fallback(
                "Cordelia",
                &format!("Steve{i}"),
                "refresh_token",
                &format!("token-{i}"),
            )
        }));
    }
    for handle in handles {
        handle
            .await
            .expect("задача сохранения credentials")
            .expect("сохранение credentials");
    }

    let stored = read_store(&dir);
    for i in 0..40 {
        assert!(
            stored.contains(&format!("Steve{i}_refresh_token")),
            "запись Steve{i} потеряна при конкурентной записи"
        );
    }
}

#[tokio::test]
async fn corrupt_store_backed_up_on_load() {
    let dir = LauncherDirGuard::acquire("credentials_corrupt_load").await;
    write_store(&dir, "{ broken");

    let error = load_fallback("Cordelia", "Steve", "refresh_token")
        .expect_err("битое хранилище не должно молча читаться");

    assert!(
        error.to_string().contains("Credentials не найдены"),
        "битое хранилище — это отсутствие записей, а не жёсткий сбой: {error}"
    );
    let backup = std::fs::read_to_string(dir.root().join("credentials.json.bak"))
        .expect("битое хранилище должно быть забэкаплено при чтении");
    assert!(backup.contains("broken"));
}

#[tokio::test]
async fn corrupt_read_keeps_store_file_in_place() {
    let dir = LauncherDirGuard::acquire("credentials_corrupt_read_keeps_file").await;
    write_store(&dir, "{ broken");

    let store = super::read_fallback_store(&store_path(&dir), "{ broken");

    assert!(store.entries.is_empty());
    assert!(
        store_path(&dir).exists(),
        "чтение битого хранилища не должно удалять или переименовывать файл"
    );
    let backup = std::fs::read_to_string(dir.root().join("credentials.json.bak"))
        .expect("битое хранилище должно быть забэкаплено");
    assert!(backup.contains("broken"));
}

#[tokio::test]
async fn concurrent_save_and_corrupt_reads_keep_store_consistent() {
    let dir = LauncherDirGuard::acquire("credentials_concurrent_corrupt").await;
    write_store(&dir, "{ broken");

    let writer = tokio::spawn(save_credential(
        "Cordelia",
        "Steve",
        "refresh_token",
        "token-race",
    ));
    let mut readers = Vec::new();
    for _ in 0..8 {
        readers.push(tokio::spawn(find_credential(
            "Cordelia",
            "Steve",
            "refresh_token",
        )));
    }

    writer
        .await
        .expect("задача сохранения")
        .expect("сохранение credentials");
    for reader in readers {
        let _ = reader.await.expect("задача чтения");
    }

    assert_eq!(
        find_credential("Cordelia", "Steve", "refresh_token")
            .await
            .expect("чтение после гонки"),
        Some("token-race".to_string()),
        "конкурентное чтение битого хранилища не должно терять свежезаписанный файл"
    );
}

#[tokio::test]
async fn failed_keyring_save_does_not_shadow_fallback_value() {
    let _dir = LauncherDirGuard::acquire("credentials_keyring_save_failure").await;

    save_credential("Cordelia", "Steve", "refresh_token", "token-stale")
        .await
        .expect("первое сохранение");
    super::arm_keyring_save_failure();
    save_credential("Cordelia", "Steve", "refresh_token", "token-fresh")
        .await
        .expect("сохранение при сбое keyring должно уходить в fallback");

    assert_eq!(
        find_credential("Cordelia", "Steve", "refresh_token")
            .await
            .expect("чтение credentials"),
        Some("token-fresh".to_string()),
        "свежий fallback-токен не должен затеняться устаревшей keyring-записью"
    );
    assert!(
        !test_keyring_contains("Cordelia_steve_refresh_token"),
        "затеняющая keyring-запись должна удаляться"
    );
}

#[tokio::test]
async fn store_with_unknown_scheme_is_reset_with_backup() {
    let dir = LauncherDirGuard::acquire("credentials_unknown_scheme").await;
    write_store(
            &dir,
            "{\"entries\":[{\"username\":\"Cordelia_Steve_refresh_token\",\"obfuscated\":\"ab\",\"scheme\":\"legacy_fnv\"}]}",
        );

    let error = load_fallback("Cordelia", "Steve", "refresh_token")
        .expect_err("запись с неизвестной схемой не должна читаться");

    assert!(
        error.to_string().contains("Credentials не найдены"),
        "неизвестная схема — это отсутствие записей: {error}"
    );
    let backup = std::fs::read_to_string(dir.root().join("credentials.json.bak"))
        .expect("хранилище с неизвестной схемой должно быть забэкаплено");
    assert!(
        backup.contains("legacy_fnv"),
        "исходные данные должны сохраняться в бэкапе: {backup}"
    );
}

#[tokio::test]
async fn corrupt_store_backed_up_before_overwrite() {
    let dir = LauncherDirGuard::acquire("credentials_corrupt_save").await;
    write_store(&dir, "{ broken");

    save_fallback("Cordelia", "Steve", "refresh_token", "token")
        .expect("сохранение после битого хранилища");

    let backup = std::fs::read_to_string(dir.root().join("credentials.json.bak"))
        .expect("битое хранилище должно быть забэкаплено");
    assert!(backup.contains("broken"));
    assert_eq!(
        load_fallback("Cordelia", "Steve", "refresh_token").unwrap(),
        "token"
    );
}

#[tokio::test]
async fn delete_credential_propagates_fallback_failure() {
    let _dir = LauncherDirGuard::acquire("credentials_delete_failure").await;
    std::fs::create_dir(super::fallback_path().expect("путь хранилища"))
        .expect("заглушка недоступного хранилища");

    assert!(
        super::delete_credential("Cordelia", "Steve", "refresh_token")
            .await
            .is_err(),
        "ошибка удаления из fallback-хранилища не должна проглатываться"
    );
}

#[tokio::test]
async fn load_fallback_resets_entry_encrypted_with_foreign_key() {
    let dir = LauncherDirGuard::acquire("credentials_foreign_key").await;

    let obfuscated = to_hex(&xor_crypt(b"refresh-token-old-toolchain", &[0xA5; 8]));
    let store = format!(
            "{{\"entries\":[{{\"username\":\"Cordelia_Steve_refresh_token\",\"obfuscated\":\"{obfuscated}\",\"scheme\":\"xor_secret\"}}]}}"
        );
    write_store(&dir, &store);

    assert!(
        load_fallback("Cordelia", "Steve", "refresh_token").is_err(),
        "запись, зашифрованная чужим ключом, не должна расшифровываться"
    );
    let stored = read_store(&dir);
    assert!(
        !stored.contains("Steve_refresh_token"),
        "нечитаемая запись должна сбрасываться: {stored}"
    );
}

#[tokio::test]
async fn corrupt_store_backed_up_on_delete() {
    let dir = LauncherDirGuard::acquire("credentials_corrupt_delete").await;
    write_store(&dir, "{ broken");

    delete_fallback("Cordelia", "Steve", "refresh_token").expect("удаление после битого хранилища");

    let backup = std::fs::read_to_string(dir.root().join("credentials.json.bak"))
        .expect("битое хранилище должно быть забэкаплено");
    assert!(backup.contains("broken"));
}

#[tokio::test]
async fn save_fallback_rejects_disallowed_suffix() {
    let dir = LauncherDirGuard::acquire("credentials_reject_suffix").await;

    let error = save_fallback("Cordelia", "Steve", "password", "secret")
        .expect_err("запрещённый суффикс должен явно отклоняться");

    assert!(
        error.to_string().contains("не сохраняется"),
        "неожиданная ошибка: {error}"
    );
    assert!(
        !store_path(&dir).exists(),
        "файл хранилища не должен создаваться для запрещённого суффикса"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn credentials_file_gets_owner_only_permissions() {
    let dir = LauncherDirGuard::acquire("credentials_permissions").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "jwt-secret").unwrap();

    assert_eq!(
        file_mode(&store_path(&dir)) & 0o777,
        0o600,
        "credentials.json должен быть доступен только владельцу"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn load_tightens_permissions_of_existing_store_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = LauncherDirGuard::acquire("credentials_permissions_load").await;

    write_store(&dir, "{\"entries\":[]}");
    std::fs::set_permissions(store_path(&dir), std::fs::Permissions::from_mode(0o644)).unwrap();

    let _ = load_fallback("Cordelia", "Steve", "refresh_token");

    assert_eq!(
        file_mode(&store_path(&dir)) & 0o777,
        0o600,
        "чтение должно подтягивать права существующего файла до 0600"
    );
}

#[tokio::test]
async fn fallback_without_secret_stores_documented_plaintext() {
    let dir = LauncherDirGuard::acquire("credentials_plain").await;
    let _unavailable = SecretUnavailableGuard::acquire();

    save_fallback("Cordelia", "Steve", "refresh_token", "plain-token").unwrap();

    let stored = read_store(&dir);
    assert!(
        stored.contains("plain-token"),
        "без keyring запись честно помечается plaintext: {stored}"
    );
    assert!(stored.contains("\"scheme\": \"plain\""));
    assert_eq!(
        load_fallback("Cordelia", "Steve", "refresh_token").unwrap(),
        "plain-token"
    );
}

#[tokio::test]
async fn xor_secret_entry_survives_transient_secret_unavailability() {
    let dir = LauncherDirGuard::acquire("credentials_transient_secret").await;

    save_fallback("Cordelia", "Steve", "refresh_token", "jwt-secret").unwrap();
    {
        let _unavailable = SecretUnavailableGuard::acquire();
        assert!(
            load_fallback("Cordelia", "Steve", "refresh_token").is_err(),
            "без секрета запись не должна расшифровываться"
        );
    }

    let stored = read_store(&dir);
    assert!(
        stored.contains("Steve_refresh_token"),
        "временная недоступность секрета не должна стирать запись: {stored}"
    );
    assert_eq!(
        load_fallback("Cordelia", "Steve", "refresh_token").unwrap(),
        "jwt-secret"
    );
}

#[test]
fn entry_scheme_serializes_snake_case() {
    let json = serde_json::to_string(&EntryScheme::XorSecret).unwrap();
    assert_eq!(json, "\"xor_secret\"");
    assert_eq!(
        serde_json::from_str::<EntryScheme>("\"plain\"").unwrap(),
        EntryScheme::Plain
    );
    assert_eq!(
        serde_json::from_str::<super::EncryptedEntry>("{\"username\":\"a\",\"obfuscated\":\"b\"}")
            .unwrap()
            .scheme,
        EntryScheme::XorSecret,
        "отсутствие поля схемы должно читаться как xor_secret"
    );
}

#[test]
fn secret_entry_key_uses_full_sha256_digest() {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(b"test-obfuscation-secret");
    hasher.update(b"Cordelia_Steve_refresh_token");
    let expected: [u8; 32] = hasher.finalize().into();

    let key = super::secret_entry_key(b"test-obfuscation-secret", "Cordelia_Steve_refresh_token");

    assert_eq!(key, expected, "ключ должен быть полным дайджестом SHA-256");
}

#[test]
fn xor_keystream_period_exceeds_eight_bytes() {
    let key = super::secret_entry_key(b"test-obfuscation-secret", "Cordelia_Steve_refresh_token");
    let zeros = [0u8; 32];

    let encrypted = xor_crypt(&zeros, &key);

    assert_ne!(
        &encrypted[0..8],
        &encrypted[8..16],
        "период гаммы не должен сводиться к 8 байтам"
    );
}

#[tokio::test]
async fn fallback_roundtrip_long_token() {
    let _dir = LauncherDirGuard::acquire("credentials_long_token").await;
    let long_token: String = (0..300)
        .map(|i| char::from(b'a' + (i % 26) as u8))
        .collect();

    save_fallback("Cordelia", "Steve", "refresh_token", &long_token)
        .expect("сохранение длинного токена");

    assert_eq!(
        load_fallback("Cordelia", "Steve", "refresh_token").expect("чтение"),
        long_token,
        "токен длиннее периода ключа должен проходить полный цикл"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn corrupt_store_backup_gets_private_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = LauncherDirGuard::acquire("credentials_bak_permissions").await;
    write_store(&dir, "{ broken");
    std::fs::set_permissions(store_path(&dir), std::fs::Permissions::from_mode(0o644)).unwrap();

    save_fallback("Cordelia", "Steve", "refresh_token", "token")
        .expect("сохранение после битого хранилища");

    assert_eq!(
        file_mode(&dir.root().join("credentials.json.bak")) & 0o777,
        0o600,
        "бэкап битого хранилища не должен наследовать широкие права исходного файла"
    );
}

#[test]
fn find_credential_source_returns_none_without_touching_error() {
    let mut storage_error = None;
    let value = find_credential_from_source(
        "TestSource",
        "Cordelia_steve_refresh_token",
        "Cordelia_steve_refresh_token",
        "refresh_token",
        || Ok(None),
        &mut storage_error,
    );

    assert!(value.is_none());
    assert!(storage_error.is_none());
}

#[test]
fn find_credential_source_returns_value_and_keeps_previous_error() {
    let mut storage_error = Some(anyhow::anyhow!("прошлый сбой"));
    let value = find_credential_from_source(
        "TestSource",
        "Cordelia_steve_refresh_token",
        "Cordelia_steve_refresh_token",
        "refresh_token",
        || Ok(Some("token-value".to_string())),
        &mut storage_error,
    );

    assert_eq!(value.as_deref(), Some("token-value"));
    assert_eq!(
        storage_error
            .expect("прошлая ошибка не должна сбрасываться")
            .to_string(),
        "прошлый сбой"
    );
}

#[tokio::test]
async fn find_credential_source_records_error_when_load_fails() {
    let _dir = LauncherDirGuard::acquire("credentials_source_error").await;
    let mut storage_error = None;
    let value = find_credential_from_source(
        "TestSource",
        "Cordelia_steve_refresh_token",
        "Cordelia_Steve_refresh_token",
        "refresh_token",
        || anyhow::bail!("сбой чтения"),
        &mut storage_error,
    );

    assert!(value.is_none());
    assert_eq!(
        storage_error.expect("сбой должен запоминаться").to_string(),
        "сбой чтения"
    );
}

#[tokio::test]
async fn find_credential_source_keeps_first_error() {
    let _dir = LauncherDirGuard::acquire("credentials_source_first_error").await;
    let mut storage_error = Some(anyhow::anyhow!("первый сбой"));
    let value = find_credential_from_source(
        "TestSource",
        "Cordelia_steve_refresh_token",
        "Cordelia_Steve_refresh_token",
        "refresh_token",
        || anyhow::bail!("второй сбой"),
        &mut storage_error,
    );

    assert!(value.is_none());
    assert_eq!(
        storage_error
            .expect("ошибка должна сохраниться")
            .to_string(),
        "первый сбой"
    );
}

#[tokio::test]
async fn purge_credential_key_removes_legacy_keyring_and_fallback() {
    let _dir = LauncherDirGuard::acquire("credentials_purge_legacy").await;
    let canonical = "Cordelia_steve_refresh_token";
    let legacy = "Cordelia_legacy_refresh_token";

    super::test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(super::stub_key(canonical), "canonical".to_string());
    super::test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(super::stub_key(legacy), "legacy".to_string());
    save_fallback("Cordelia", "legacy", "refresh_token", "legacy-fallback")
        .expect("legacy fallback-запись");

    purge_credential_key(canonical, legacy, "refresh_token");

    assert!(
        test_keyring_contains(canonical),
        "канонический ключ не должен удаляться"
    );
    assert!(
        !test_keyring_contains(legacy),
        "legacy-ключ должен удаляться из keyring"
    );
    assert!(
        load_fallback("Cordelia", "legacy", "refresh_token").is_err(),
        "legacy fallback-запись должна удаляться"
    );
}

#[tokio::test]
async fn purge_credential_key_keeps_keyring_for_same_target() {
    let _dir = LauncherDirGuard::acquire("credentials_purge_same_target").await;
    let key = "Cordelia_steve_refresh_token";

    super::test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(super::stub_key(key), "value".to_string());
    save_fallback("Cordelia", "steve", "refresh_token", "fallback-value").expect("fallback-запись");

    purge_credential_key(key, key, "refresh_token");

    assert!(
        test_keyring_contains(key),
        "keyring-запись с тем же ключом не должна удаляться"
    );
    assert!(
        load_fallback("Cordelia", "steve", "refresh_token").is_err(),
        "fallback-запись должна удаляться даже при совпадении ключа"
    );
}

#[tokio::test]
async fn purge_credential_key_tolerates_fallback_failure() {
    let dir = LauncherDirGuard::acquire("credentials_purge_fallback_error").await;
    let canonical = "Cordelia_steve_refresh_token";
    let legacy = "Cordelia_legacy_refresh_token";

    std::fs::create_dir(dir.root().join("credentials.json")).expect("каталог на месте файла");
    super::test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(super::stub_key(legacy), "legacy".to_string());

    purge_credential_key(canonical, legacy, "refresh_token");

    assert!(
        !test_keyring_contains(legacy),
        "legacy-ключ должен удаляться даже при сбое fallback-хранилища"
    );
}
