use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crate::{
    log_err, log_info,
    utils::download_file::write_atomic_sync_private,
    utils::env_info::launcher_path,
    utils::errors::LauncherError,
    utils::fs_ops::ensure_parent_dir_sync,
    utils::hex::{from_hex, to_hex},
};

#[cfg(not(test))]
use crate::utils::env_info::get_launcher_name;

const FALLBACK_ALLOWED_SUFFIXES: &[&str] = &["refresh_token", "uuid"];
#[cfg(not(test))]
const SECRET_ACCOUNT: &str = "fallback_obfuscation_secret";

static FALLBACK_STORE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn fallback_store_lock() -> &'static Mutex<()> {
    FALLBACK_STORE_LOCK.get_or_init(|| Mutex::new(()))
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
enum EntryScheme {
    #[default]
    XorSecret,
    Plain,
}

#[derive(Serialize, Deserialize)]
struct EncryptedEntry {
    username: String,
    obfuscated: String,
    #[serde(default)]
    scheme: EntryScheme,
}

#[derive(Serialize, Deserialize, Default)]
struct CredentialStore {
    entries: Vec<EncryptedEntry>,
}

fn fallback_path() -> Result<PathBuf> {
    let base = launcher_path(None)?;
    Ok(base.join("credentials.json"))
}

fn read_fallback_store(path: &std::path::Path, content: &str) -> CredentialStore {
    match serde_json::from_str(content) {
        Ok(store) => store,
        Err(e) => {
            let backup_path = path.with_extension("json.bak");
            log_err!(
                "Хранилище credentials повреждено: {:?}, битый файл сохранён в {:?} ({})",
                path,
                backup_path,
                e
            );
            let _ = fs::write(&backup_path, content);
            ensure_private_mode(&backup_path);
            CredentialStore::default()
        }
    }
}

fn secret_entry_key(secret: &[u8], key_name: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(secret);
    hasher.update(key_name.as_bytes());
    hasher.finalize().into()
}

fn xor_crypt(data: &[u8], key: &[u8]) -> Vec<u8> {
    data.iter()
        .zip(key.iter().cycle())
        .map(|(d, k)| d ^ k)
        .collect()
}

#[cfg(test)]
static TEST_SECRET_UNAVAILABLE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
static TEST_TRANSIENT_READ_FAILURE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
static TEST_KEYRING_SAVE_FAILURE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
fn stub_key(key_name: &str) -> String {
    #[cfg(windows)]
    {
        key_name.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        key_name.to_string()
    }
}

#[cfg(test)]
fn test_keyring() -> &'static Mutex<std::collections::HashMap<String, String>> {
    static TEST_KEYRING: OnceLock<Mutex<std::collections::HashMap<String, String>>> =
        OnceLock::new();
    TEST_KEYRING.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

#[cfg(test)]
pub(crate) fn clear_test_keyring() {
    test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
}

#[cfg(test)]
pub(crate) fn test_keyring_contains(key_name: &str) -> bool {
    test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains_key(&stub_key(key_name))
}

#[cfg(test)]
pub(crate) fn arm_transient_read_failure() {
    TEST_TRANSIENT_READ_FAILURE.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
pub(crate) fn arm_keyring_save_failure() {
    TEST_KEYRING_SAVE_FAILURE.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
struct SecretUnavailableGuard;

#[cfg(test)]
impl SecretUnavailableGuard {
    fn acquire() -> Self {
        TEST_SECRET_UNAVAILABLE.store(true, std::sync::atomic::Ordering::Relaxed);
        Self
    }
}

#[cfg(test)]
impl Drop for SecretUnavailableGuard {
    fn drop(&mut self) {
        TEST_SECRET_UNAVAILABLE.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

fn obfuscation_secret() -> Option<Vec<u8>> {
    #[cfg(test)]
    {
        if TEST_SECRET_UNAVAILABLE.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        Some(b"test-obfuscation-secret".to_vec())
    }
    #[cfg(not(test))]
    {
        keyring_obfuscation_secret()
    }
}

#[cfg(not(test))]
fn keyring_obfuscation_secret() -> Option<Vec<u8>> {
    let entry = match keyring::Entry::new(&get_launcher_name(), SECRET_ACCOUNT) {
        Ok(entry) => entry,
        Err(e) => {
            log_err!("Не удалось открыть keyring-запись секрета обфускации: {e}");
            return None;
        }
    };
    match entry.get_password() {
        Ok(secret_hex) => match from_hex(&secret_hex) {
            Ok(secret) if !secret.is_empty() => Some(secret),
            _ => {
                log_err!("Секрет обфускации в keyring повреждён, fallback-хранилище работает в plaintext");
                None
            }
        },
        Err(keyring::Error::NoEntry) => {
            let secret = uuid::Uuid::new_v4().as_bytes().to_vec();
            match entry.set_password(&to_hex(&secret)) {
                Ok(()) => Some(secret),
                Err(e) => {
                    log_err!("Не удалось сохранить секрет обфускации в keyring: {e}, fallback-хранилище работает в plaintext");
                    None
                }
            }
        }
        Err(e) => {
            log_err!("Keyring недоступен для секрета обфускации: {e}, fallback-хранилище работает в plaintext");
            None
        }
    }
}

fn encrypt_entry_value(secret: Option<&[u8]>, key_name: &str, value: &str) -> EncryptedEntry {
    let scheme = if secret.is_some() {
        EntryScheme::XorSecret
    } else {
        EntryScheme::Plain
    };
    let obfuscated = match secret {
        Some(secret) => to_hex(&xor_crypt(
            value.as_bytes(),
            &secret_entry_key(secret, key_name),
        )),
        None => value.to_string(),
    };
    EncryptedEntry {
        username: key_name.to_string(),
        obfuscated,
        scheme,
    }
}

fn decrypt_entry_value(entry: &EncryptedEntry, secret: Option<&[u8]>) -> Option<String> {
    match entry.scheme {
        EntryScheme::Plain => Some(entry.obfuscated.clone()),
        EntryScheme::XorSecret => {
            let secret = secret?;
            let ciphertext = from_hex(&entry.obfuscated).ok()?;
            let decrypted = xor_crypt(&ciphertext, &secret_entry_key(secret, &entry.username));
            String::from_utf8(decrypted).ok()
        }
    }
}

fn mutate_fallback_store(
    create_if_missing: bool,
    mutate: impl FnOnce(&mut CredentialStore),
) -> Result<()> {
    let _guard = fallback_store_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let path = fallback_path()?;
    if !path.exists() && !create_if_missing {
        return Ok(());
    }
    ensure_parent_dir_sync(&path)?;

    let mut store = if path.exists() {
        let content = fs::read_to_string(&path)
            .with_context(|| format!("Не удалось прочитать {:?}", path))?;
        read_fallback_store(&path, &content)
    } else {
        CredentialStore::default()
    };

    mutate(&mut store);

    let content = serde_json::to_string_pretty(&store)
        .context("Не удалось сериализовать хранилище credentials")?;
    write_atomic_sync_private(&path, content.as_bytes())
        .with_context(|| format!("Не удалось записать {:?}", path))?;
    Ok(())
}

#[cfg(unix)]
fn ensure_private_mode(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(metadata) = fs::metadata(path) {
        let mode = metadata.permissions().mode();
        if mode & 0o077 != 0 {
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
    }
}

#[cfg(not(unix))]
fn ensure_private_mode(_path: &std::path::Path) {}

fn ensure_fallback_suffix_allowed(key_suffix: &str) -> Result<()> {
    if !FALLBACK_ALLOWED_SUFFIXES.contains(&key_suffix) {
        anyhow::bail!("\"{key_suffix}\" не сохраняется в fallback-хранилище");
    }
    Ok(())
}

fn save_fallback_key(key_name: &str, value: &str) -> Result<()> {
    let entry = encrypt_entry_value(obfuscation_secret().as_deref(), key_name, value);
    mutate_fallback_store(true, |store| {
        store.entries.retain(|e| e.username != key_name);
        store.entries.insert(0, entry);
    })
}

#[cfg(test)]
pub(crate) fn save_fallback(
    project: &str,
    username: &str,
    key_suffix: &str,
    value: &str,
) -> Result<()> {
    ensure_fallback_suffix_allowed(key_suffix)?;
    save_fallback_key(&keyring_key(project, username, key_suffix), value)
}

fn read_fallback_entry(key_name: &str) -> Result<Option<EncryptedEntry>> {
    let _guard = fallback_store_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let path = fallback_path()?;
    if !path.exists() {
        return Ok(None);
    }

    let content =
        fs::read_to_string(&path).with_context(|| format!("Не удалось прочитать {:?}", path))?;
    ensure_private_mode(&path);
    let store = read_fallback_store(&path, &content);
    Ok(store.entries.into_iter().find(|e| e.username == key_name))
}

fn find_fallback_key(key_name: &str) -> Result<Option<String>> {
    let Some(entry) = read_fallback_entry(key_name)? else {
        return Ok(None);
    };

    let secret = obfuscation_secret();
    if entry.scheme == EntryScheme::XorSecret && secret.is_none() {
        anyhow::bail!(
            "Секрет обфускации недоступен, запись \"{key_name}\" не может быть расшифрована"
        );
    }

    match decrypt_entry_value(&entry, secret.as_deref()) {
        Some(value) => Ok(Some(value)),
        None => {
            log_info!(
                "Fallback-хранилище: запись \"{key_name}\" не расшифрована (алгоритм ключа обновлён), запись сброшена, потребуется повторный вход"
            );
            let _ = delete_fallback_key(key_name);
            anyhow::bail!("Не удалось расшифровать credentials")
        }
    }
}

#[cfg(test)]
fn load_fallback_key(key_name: &str) -> Result<String> {
    find_fallback_key(key_name)?
        .ok_or_else(|| anyhow::anyhow!("Credentials не найдены в хранилище"))
}

#[cfg(test)]
pub(crate) fn load_fallback(project: &str, username: &str, key_suffix: &str) -> Result<String> {
    load_fallback_key(&keyring_key(project, username, key_suffix))
}

fn delete_fallback_key(key_name: &str) -> Result<()> {
    mutate_fallback_store(false, |store| {
        store.entries.retain(|e| e.username != key_name);
    })
}

#[cfg(test)]
pub(crate) fn delete_fallback(project: &str, username: &str, key_suffix: &str) -> Result<()> {
    delete_fallback_key(&keyring_key(project, username, key_suffix))
}

fn keyring_key(project: &str, username: &str, key_suffix: &str) -> String {
    format!("{}_{}_{}", project, username, key_suffix)
}

fn normalized_username(username: &str) -> String {
    username.trim().to_lowercase()
}

fn credential_key_names(project: &str, username: &str, key_suffix: &str) -> Vec<String> {
    let canonical = keyring_key(project, &normalized_username(username), key_suffix);
    let legacy = keyring_key(project, username.trim(), key_suffix);
    if canonical == legacy {
        vec![canonical]
    } else {
        vec![canonical, legacy]
    }
}

async fn run_credential_task<T>(
    project: &str,
    username: &str,
    key_suffix: &str,
    task_context: &str,
    op: impl FnOnce(&str, &str, &str) -> Result<T> + Send + 'static,
) -> Result<T>
where
    T: Send + 'static,
{
    let (project, username, key_suffix) = (
        project.to_string(),
        username.to_string(),
        key_suffix.to_string(),
    );
    let task_context = task_context.to_string();
    LauncherError::classify(
        tokio::task::spawn_blocking(move || op(&project, &username, &key_suffix))
            .await
            .context(task_context)?,
        LauncherError::CredentialsStorage,
    )
}

#[cfg(not(test))]
fn open_keyring_entry(key_name: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(&get_launcher_name(), key_name)
        .context("Не удалось получить доступ к хранилищу")
}

#[cfg(test)]
fn keyring_save(key_name: &str, _key_suffix: &str, value: &str) -> Result<()> {
    if TEST_KEYRING_SAVE_FAILURE.swap(false, std::sync::atomic::Ordering::Relaxed) {
        anyhow::bail!("Тестовая заглушка: сбой записи keyring");
    }
    test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(stub_key(key_name), value.to_string());
    Ok(())
}

#[cfg(not(test))]
fn keyring_save(key_name: &str, key_suffix: &str, value: &str) -> Result<()> {
    open_keyring_entry(key_name)?
        .set_password(value)
        .with_context(|| format!("Не удалось сохранить {key_suffix} в keyring"))
}

#[cfg(test)]
fn keyring_load(key_name: &str, _key_suffix: &str) -> Result<Option<String>> {
    Ok(test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&stub_key(key_name))
        .cloned())
}

#[cfg(not(test))]
fn keyring_load(key_name: &str, key_suffix: &str) -> Result<Option<String>> {
    match open_keyring_entry(key_name)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => {
            Err(anyhow::Error::new(e)
                .context(format!("Не удалось прочитать {key_suffix} из keyring")))
        }
    }
}

#[cfg(test)]
fn keyring_delete(key_name: &str, _key_suffix: &str) -> Result<()> {
    test_keyring()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&stub_key(key_name));
    Ok(())
}

#[cfg(not(test))]
fn keyring_delete(key_name: &str, key_suffix: &str) -> Result<()> {
    match open_keyring_entry(key_name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => {
            Err(anyhow::Error::new(e)
                .context(format!("Не удалось удалить {key_suffix} из keyring")))
        }
    }
}

#[cfg(test)]
fn is_keyring_unavailable(_error: &anyhow::Error) -> bool {
    false
}

#[cfg(not(test))]
fn is_keyring_unavailable(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause.downcast_ref::<keyring::Error>().is_some_and(|err| {
            matches!(
                err,
                keyring::Error::PlatformFailure(_) | keyring::Error::NoStorageAccess(_)
            )
        })
    })
}

pub async fn save_credential(
    project: &str,
    username: &str,
    key_suffix: &str,
    value: &str,
) -> Result<()> {
    let value = value.to_string();
    run_credential_task(
        project,
        username,
        key_suffix,
        "Не удалось выполнить задачу сохранения credentials",
        move |project, username, key_suffix| {
            save_credential_sync(project, username, key_suffix, &value)
        },
    )
    .await
}

fn save_credential_sync(
    project: &str,
    username: &str,
    key_suffix: &str,
    value: &str,
) -> Result<()> {
    let key_names = credential_key_names(project, username, key_suffix);
    let canonical_key = &key_names[0];

    if let Err(e) = keyring_save(canonical_key, key_suffix, value) {
        log_err!("Keyring save {}: ошибка {:?}", key_suffix, e);
        ensure_fallback_suffix_allowed(key_suffix)?;
        save_fallback_key(canonical_key, value)?;
        if let Err(e) = keyring_delete(canonical_key, key_suffix) {
            log_err!("Keyring delete {}: ошибка {}", key_suffix, e);
        }
    }

    remove_legacy_credentials(canonical_key, &key_names[1..], key_suffix);
    Ok(())
}

fn is_same_keyring_target(a: &str, b: &str) -> bool {
    #[cfg(windows)]
    {
        a.eq_ignore_ascii_case(b)
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

fn purge_credential_key(canonical_key: &str, key_name: &str, key_suffix: &str) {
    if !is_same_keyring_target(key_name, canonical_key) {
        if let Err(e) = keyring_delete(key_name, key_suffix) {
            log_err!("Keyring delete {}: ошибка {}", key_suffix, e);
        }
    }
    if let Err(e) = delete_fallback_key(key_name) {
        log_err!("Fallback delete {}: ошибка {}", key_suffix, e);
    }
}

fn remove_legacy_credentials(canonical_key: &str, key_names: &[String], key_suffix: &str) {
    for key_name in key_names {
        purge_credential_key(canonical_key, key_name, key_suffix);
    }
}

fn migrate_legacy_credential(canonical_key: &str, found_key: &str, value: &str, key_suffix: &str) {
    if found_key == canonical_key {
        return;
    }
    match keyring_save(canonical_key, key_suffix, value) {
        Ok(()) => {
            purge_credential_key(canonical_key, found_key, key_suffix);
            log_info!(
                "Хранилище credentials: запись \"{found_key}\" перенесена под нормализованный ключ"
            );
        }
        Err(e) => log_err!(
            "Хранилище credentials: не удалось перенести запись \"{found_key}\" под нормализованный ключ: {e:#}"
        ),
    }
}

pub async fn find_credential(
    project: &str,
    username: &str,
    key_suffix: &str,
) -> Result<Option<String>> {
    #[cfg(test)]
    {
        if TEST_TRANSIENT_READ_FAILURE.swap(false, std::sync::atomic::Ordering::Relaxed) {
            anyhow::bail!("Тестовая заглушка: транзиентный сбой чтения хранилища");
        }
    }
    run_credential_task(
        project,
        username,
        key_suffix,
        "Не удалось выполнить задачу чтения credentials",
        find_credential_sync,
    )
    .await
}

fn find_credential_from_source(
    source: &str,
    canonical_key: &str,
    key_name: &str,
    key_suffix: &str,
    load: impl FnOnce() -> Result<Option<String>>,
    storage_error: &mut Option<anyhow::Error>,
) -> Option<String> {
    match load() {
        Ok(Some(value)) => {
            migrate_legacy_credential(canonical_key, key_name, &value, key_suffix);
            Some(value)
        }
        Ok(None) => None,
        Err(e) => {
            log_err!("{} load {}: ошибка {}", source, key_suffix, e);
            storage_error.get_or_insert(e);
            None
        }
    }
}

fn find_credential_sync(project: &str, username: &str, key_suffix: &str) -> Result<Option<String>> {
    let key_names = credential_key_names(project, username, key_suffix);
    let canonical_key = &key_names[0];
    let mut storage_error: Option<anyhow::Error> = None;

    for key_name in &key_names {
        if let Some(value) = find_credential_from_source(
            "Keyring",
            canonical_key,
            key_name,
            key_suffix,
            || keyring_load(key_name, key_suffix),
            &mut storage_error,
        ) {
            return Ok(Some(value));
        }
        if let Some(value) = find_credential_from_source(
            "Fallback",
            canonical_key,
            key_name,
            key_suffix,
            || find_fallback_key(key_name),
            &mut storage_error,
        ) {
            return Ok(Some(value));
        }
    }

    match storage_error {
        Some(e) => Err(e.context("Не удалось прочитать сохранённые учётные данные")),
        None => Ok(None),
    }
}

#[cfg(test)]
pub async fn get_credential(project: &str, username: &str, key_suffix: &str) -> Result<String> {
    find_credential(project, username, key_suffix)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Credentials не найдены в хранилище"))
}

pub async fn delete_credential(project: &str, username: &str, key_suffix: &str) -> Result<()> {
    run_credential_task(
        project,
        username,
        key_suffix,
        "Не удалось выполнить задачу удаления credentials",
        delete_credential_sync,
    )
    .await
}

fn delete_credential_sync(project: &str, username: &str, key_suffix: &str) -> Result<()> {
    let key_names = credential_key_names(project, username, key_suffix);
    let mut first_error: Option<anyhow::Error> = None;

    for key_name in &key_names {
        if let Err(e) = delete_credential_key(key_name, key_suffix) {
            first_error.get_or_insert(e);
        }
    }

    match first_error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn delete_credential_key(key_name: &str, key_suffix: &str) -> Result<()> {
    let keyring_delete = keyring_delete(key_name, key_suffix);

    if let Err(e) = &keyring_delete {
        log_err!("Keyring delete {}: ошибка {}", key_suffix, e);
    }

    let keyring_unavailable = keyring_delete
        .as_ref()
        .err()
        .is_some_and(is_keyring_unavailable);

    let fallback_result = delete_fallback_key(key_name);

    if keyring_unavailable {
        return fallback_result;
    }

    let keyring_err = match keyring_delete {
        Ok(()) => return fallback_result,
        Err(e) => e,
    };

    match fallback_result {
        Ok(()) => Err(keyring_err),
        Err(fallback_err) => Err(keyring_err.context(format!(
            "также не удалось очистить fallback-хранилище: {fallback_err}"
        ))),
    }
}

#[cfg(test)]
mod tests;
