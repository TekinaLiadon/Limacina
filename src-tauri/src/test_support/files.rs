use std::path::{Path, PathBuf};

use super::guards::LauncherDirGuard;

pub fn write_test_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("создание каталога");
    }
    std::fs::write(path, bytes).expect("запись файла");
}

pub fn write_fake_java_binary(root: &Path, relative: &str) -> PathBuf {
    let java = root.join(relative);
    std::fs::create_dir_all(java.parent().expect("папка java")).expect("создание папки java");
    std::fs::write(&java, b"").expect("создание файла java");
    java
}

#[cfg(unix)]
pub fn write_executable_script(dir: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = dir.join(name);
    std::fs::write(&path, body).expect("запись скрипта-заглушки");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("права на исполнение");
    path
}

pub fn seed_project_dir(
    dir: &LauncherDirGuard,
    project: &str,
    sub: &str,
    files: &[(&str, &[u8])],
) -> PathBuf {
    let target = dir.project_dir(project).join(sub);
    std::fs::create_dir_all(&target).expect("создание папки проекта");
    for (name, content) in files {
        std::fs::write(target.join(name), content).expect("запись тестового файла");
    }
    target
}

pub fn dir_snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut entries = Vec::new();
    collect_snapshot(dir, dir, &mut entries);
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    entries
}

fn collect_snapshot(root: &Path, dir: &Path, entries: &mut Vec<(PathBuf, Vec<u8>)>) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_dir() {
            collect_snapshot(root, &path, entries);
        } else {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            let content = std::fs::read(&path).expect("чтение снимка папки");
            entries.push((rel, content));
        }
    }
}
