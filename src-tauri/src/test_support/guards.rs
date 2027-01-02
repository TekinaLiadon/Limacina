use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

pub static BANDWIDTH_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub async fn lock_bandwidth_tests() -> tokio::sync::MutexGuard<'static, ()> {
    BANDWIDTH_TEST_LOCK.lock().await
}

pub static LAUNCHER_RATE_LIMIT_TEST_LOCK: tokio::sync::Mutex<()> =
    tokio::sync::Mutex::const_new(());

pub async fn lock_launcher_rate_limit_tests() -> tokio::sync::MutexGuard<'static, ()> {
    LAUNCHER_RATE_LIMIT_TEST_LOCK.lock().await
}

pub static LAUNCHER_RATE_LIMIT_SYNC_LOCK: Mutex<()> = Mutex::new(());

pub fn lock_launcher_rate_limit_tests_blocking() -> MutexGuard<'static, ()> {
    LAUNCHER_RATE_LIMIT_SYNC_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub static LAUNCHER_DIR_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
pub const TEST_LOCK_TIMEOUT: Duration = Duration::from_secs(60);

pub async fn lock_launcher_dir(timeout: Duration) -> tokio::sync::MutexGuard<'static, ()> {
    match tokio::time::timeout(timeout, LAUNCHER_DIR_LOCK.lock()).await {
        Ok(permit) => permit,
        Err(_) => panic!(
            "Таймаут ожидания LAUNCHER_DIR_LOCK ({timeout:?}): возможна инверсия порядка блокировок LauncherDirGuard и CaptureGuard"
        ),
    }
}

pub struct LauncherDirGuard {
    _permit: tokio::sync::MutexGuard<'static, ()>,
    root: std::path::PathBuf,
}

impl LauncherDirGuard {
    pub async fn acquire(label: &str) -> Self {
        let permit = lock_launcher_dir(TEST_LOCK_TIMEOUT).await;
        let root =
            std::env::temp_dir().join(format!("limacina_it_{}_{}", label, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("создание тестовой директории лаунчера");
        crate::auth::storage::clear_test_keyring();
        crate::state::launcher_config::LauncherConfig::override_resolved_launcher_path_for_tests(
            &root,
        );
        Self {
            _permit: permit,
            root,
        }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    pub fn project_dir(&self, project: &str) -> std::path::PathBuf {
        self.root.join("project").join(project)
    }

    pub fn write_broken_install_manifest(&self, project: &str) {
        let manifest_path = self
            .root()
            .join("manifest")
            .join(format!("installed_{project}.json"));
        std::fs::create_dir_all(manifest_path.parent().expect("родительская директория")).unwrap();
        std::fs::write(&manifest_path, "{ это невалидный json").unwrap();
    }
}

impl Drop for LauncherDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub struct ConfigFileGuard {
    previous: Option<std::path::PathBuf>,
}

impl ConfigFileGuard {
    pub fn acquire(root: &std::path::Path, name: &str) -> Self {
        let previous =
            crate::state::launcher_config::set_config_file_path_for_tests(Some(root.join(name)));
        Self { previous }
    }
}

impl Drop for ConfigFileGuard {
    fn drop(&mut self) {
        crate::state::launcher_config::set_config_file_path_for_tests(self.previous.take());
    }
}

pub struct TempDir(pub std::path::PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "limacina_test_{}_{}",
            tag,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).expect("создание временной папки");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static ENV_VAR_LOCK: Mutex<()> = Mutex::new(());

pub struct EnvVarGuard {
    key: &'static str,
    original: Option<String>,
    _permit: MutexGuard<'static, ()>,
}

impl EnvVarGuard {
    pub fn acquire(key: &'static str, value: Option<&str>) -> Self {
        let permit = ENV_VAR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let original = std::env::var(key).ok();
        match value {
            Some(value) => std::env::set_var(key, value),
            None => std::env::remove_var(key),
        }
        Self {
            key,
            original,
            _permit: permit,
        }
    }

    pub fn lock(key: &'static str) -> Self {
        let permit = ENV_VAR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let original = std::env::var(key).ok();
        Self {
            key,
            original,
            _permit: permit,
        }
    }
}

impl Drop for EnvVarGuard {
    fn drop(&mut self) {
        match &self.original {
            Some(value) => std::env::set_var(self.key, value),
            None => std::env::remove_var(self.key),
        }
    }
}

pub struct TestLock {
    lock: Mutex<()>,
}

impl TestLock {
    pub const fn new() -> Self {
        Self {
            lock: Mutex::new(()),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Default for TestLock {
    fn default() -> Self {
        Self::new()
    }
}

pub static GAME_REGISTRY_TEST_LOCK: TestLock = TestLock::new();
pub static LAUNCH_STEP_TEST_LOCK: TestLock = TestLock::new();

pub fn lock_game_registry_tests() -> MutexGuard<'static, ()> {
    GAME_REGISTRY_TEST_LOCK.lock()
}

pub fn lock_launch_step_tests() -> MutexGuard<'static, ()> {
    LAUNCH_STEP_TEST_LOCK.lock()
}
