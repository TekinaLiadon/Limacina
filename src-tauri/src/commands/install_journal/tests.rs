use super::*;
use crate::test_support::LauncherDirGuard;

fn journal(project: &str, fingerprint: &str, completed: &[&str]) -> InstallJournal {
    InstallJournal {
        project: project.to_string(),
        fingerprint: fingerprint.to_string(),
        completed: completed.iter().map(|s| s.to_string()).collect(),
    }
}

fn plan(steps: &[&str]) -> Vec<String> {
    steps.iter().map(|s| s.to_string()).collect()
}

#[tokio::test]
async fn record_and_load_round_trip_resumes_completed_steps() {
    let _guard = LauncherDirGuard::acquire("install_journal").await;
    record_step("Cordelia", "fp1", "install.java")
        .await
        .unwrap();
    record_step("Cordelia", "fp1", "install.files")
        .await
        .unwrap();
    record_step("Cordelia", "fp1", "install.java")
        .await
        .unwrap();

    let journal = read_journal("Cordelia").await.unwrap().unwrap();
    assert_eq!(journal.completed, vec!["install.java", "install.files"]);

    let completed = completed_from_journal(
        read_journal("Cordelia").await.unwrap(),
        "Cordelia",
        "fp1",
        &plan(&[
            "install.java",
            "install.files",
            "install.mods",
            "install.minecraft",
        ]),
    );
    assert_eq!(completed, vec!["install.java", "install.files"]);
}

#[tokio::test]
async fn fingerprint_mismatch_starts_from_scratch() {
    let _guard = LauncherDirGuard::acquire("install_journal_fp").await;
    record_step("Cordelia", "fp1", "install.java")
        .await
        .unwrap();

    let completed = completed_from_journal(
        read_journal("Cordelia").await.unwrap(),
        "Cordelia",
        "fp2",
        &plan(&["install.java"]),
    );
    assert!(completed.is_empty());
}

#[tokio::test]
async fn completed_step_outside_plan_invalidates_journal() {
    let _guard = LauncherDirGuard::acquire("install_journal_plan").await;
    write_journal(
        "Cordelia",
        &journal("Cordelia", "fp1", &["install.java", "install.unknown"]),
    )
    .await
    .unwrap();

    let completed = completed_from_journal(
        read_journal("Cordelia").await.unwrap(),
        "Cordelia",
        "fp1",
        &plan(&["install.java", "install.files"]),
    );
    assert!(completed.is_empty());
}

#[tokio::test]
async fn corrupted_journal_starts_from_scratch() {
    let _guard = LauncherDirGuard::acquire("install_journal_corrupt").await;
    let path = journal_path("Cordelia").unwrap();
    tokio::fs::create_dir_all(path.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(&path, "{ not json").await.unwrap();

    assert!(read_journal("Cordelia").await.unwrap().is_none());
    assert!(completed_from_journal(
        read_journal("Cordelia").await.unwrap(),
        "Cordelia",
        "fp1",
        &plan(&["install.java"]),
    )
    .is_empty());
}

#[tokio::test]
async fn record_after_fingerprint_change_replaces_journal() {
    let _guard = LauncherDirGuard::acquire("install_journal_switch").await;
    record_step("Cordelia", "fp1", "install.java")
        .await
        .unwrap();
    record_step("Cordelia", "fp2", "install.files")
        .await
        .unwrap();

    let stored = read_journal("Cordelia").await.unwrap().unwrap();
    assert_eq!(stored.fingerprint, "fp2");
    assert_eq!(stored.completed, vec!["install.files"]);
}

#[tokio::test]
async fn clear_removes_journal_file() {
    let _guard = LauncherDirGuard::acquire("install_journal_clear").await;
    record_step("Cordelia", "fp1", "install.java")
        .await
        .unwrap();
    assert!(read_journal("Cordelia").await.unwrap().is_some());

    clear_journal("Cordelia").await.unwrap();

    assert!(read_journal("Cordelia").await.unwrap().is_none());
    clear_journal("Cordelia").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_records_keep_all_steps() {
    let _guard = LauncherDirGuard::acquire("install_journal_concurrent").await;

    let handles: Vec<_> = (0..8)
        .map(|i| {
            tokio::spawn(async move { record_step("Cordelia", "fp1", &format!("step.{i}")).await })
        })
        .collect();
    for handle in handles {
        handle
            .await
            .expect("задача записи шага")
            .expect("запись шага");
    }

    let stored = read_journal("Cordelia").await.unwrap().unwrap();
    assert_eq!(
        stored.completed.len(),
        8,
        "конкурентные записи не должны терять шаги: {:?}",
        stored.completed
    );
}

#[test]
fn journal_path_rejects_unsafe_project_names() {
    assert!(journal_path("../evil").is_err());
    assert!(journal_path("/abs").is_err());
    assert!(journal_path("Cordelia").is_ok());
}
