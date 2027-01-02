use super::{extract_java_major, find_java, probe_java_major, repair_java_path};
#[cfg(unix)]
use crate::test_support::write_executable_script;
use crate::test_support::{write_fake_java_binary, LauncherDirGuard, TempDir};
use std::path::{Path, PathBuf};

#[test]
fn find_java_prefers_explicit_path() {
    assert_eq!(
        find_java(Some("/opt/jdk/bin/java".to_string())).expect("явный путь"),
        PathBuf::from("/opt/jdk/bin/java"),
        "явный путь используется как есть, без проверок существования"
    );
}

#[tokio::test]
async fn repair_java_path_replaces_stale_launcher_root() {
    let guard = LauncherDirGuard::acquire("java_repair").await;
    let java = write_fake_java_binary(guard.root(), "java/21/eclipse/bin/java");

    let stale = PathBuf::from("/home/old-launcher/java/21/eclipse/bin/java");
    assert_eq!(repair_java_path(&stale), Some(java));
}

#[tokio::test]
async fn repair_java_path_without_candidate_returns_none() {
    let _guard = LauncherDirGuard::acquire("java_repair_no_candidate").await;

    let stale = PathBuf::from("/home/old-launcher/java/21/eclipse/bin/java");
    assert_eq!(repair_java_path(&stale), None);
}

#[tokio::test]
async fn repair_java_path_without_java_tail_returns_none() {
    let _guard = LauncherDirGuard::acquire("java_repair_no_tail").await;

    assert_eq!(repair_java_path(Path::new("/usr/bin/java")), None);
    assert_eq!(repair_java_path(Path::new("/opt/jdk/bin/javaw")), None);
}

#[test]
fn extract_java_major_returns_none_without_valid_quoted_major() {
    assert_eq!(extract_java_major(""), None);
    assert_eq!(extract_java_major("no quotes at all"), None);
    assert_eq!(extract_java_major(r#"openjdk version "21.0.3"#), None);
    assert_eq!(extract_java_major(r#""""#), None);
    assert_eq!(extract_java_major(r#""1""#), None);
    assert_eq!(extract_java_major(r#""1.x""#), None);
    assert_eq!(extract_java_major(r#""not-a-number""#), None);
}

#[test]
fn extract_java_major_trims_and_reads_the_first_quoted_version() {
    assert_eq!(extract_java_major(r#"openjdk version " 17 ""#), Some(17));
    assert_eq!(extract_java_major(r#""1.8.0" then "21""#), Some(8));
}

#[cfg(unix)]
#[tokio::test]
async fn probe_java_major_reads_banner_from_stdout_or_stderr() {
    let dir = TempDir::new("java_probe_banner");
    let stdout = write_executable_script(
        &dir.0,
        "java21",
        "#!/bin/sh\necho 'openjdk version \"21.0.4\" 2024-04-16'\n",
    );
    let stderr = write_executable_script(
        &dir.0,
        "java17",
        "#!/bin/sh\necho 'openjdk version \"17.0.9\"' >&2\n",
    );

    assert_eq!(probe_java_major(&stdout).await, Some(21));
    assert_eq!(probe_java_major(&stderr).await, Some(17));
}

#[tokio::test]
async fn probe_java_major_returns_none_for_missing_binary_or_silent_output() {
    let dir = TempDir::new("java_probe_empty");
    assert_eq!(probe_java_major(&dir.0.join("missing")).await, None);

    #[cfg(unix)]
    {
        let silent = write_executable_script(&dir.0, "silent", "#!/bin/sh\nexit 0\n");
        assert_eq!(probe_java_major(&silent).await, None);
    }
}
