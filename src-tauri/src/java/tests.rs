use super::{adoptium_os, get_java_version};
use crate::minecraft::vanilla::structs::VersionDetailsManifest;
#[cfg(not(target_os = "windows"))]
use crate::test_support::{write_test_tar_gz, TempDir};

#[cfg(not(target_os = "windows"))]
fn write_default_jdk_archive(archive_path: &std::path::Path) {
    write_test_tar_gz(
        archive_path,
        "jdk-21-test",
        &[("bin/java", &b"elf"[..]), ("release", &b"JAVA_HOME"[..])],
    );
}

#[cfg(not(target_os = "windows"))]
fn staged_java_env(tag: &str) -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = TempDir::new(tag);
    let java_parent = dir.0.join("21");
    std::fs::create_dir_all(&java_parent).expect("создание папки версии Java");
    let archive_path = java_parent.join("archive.tar.gz");
    write_default_jdk_archive(&archive_path);
    (dir, java_parent, archive_path)
}

#[cfg(not(target_os = "windows"))]
fn assert_staged_install(java_parent: &std::path::Path, exe: &std::path::Path) {
    assert_eq!(exe, java_parent.join("eclipse").join("bin").join("java"));
    assert_eq!(
        std::fs::read(java_parent.join("eclipse").join("release")).expect("чтение release"),
        b"JAVA_HOME"
    );
}

#[cfg(not(target_os = "windows"))]
fn extract_env(tag: &str) -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = TempDir::new(tag);
    let archive_path = dir.0.join("archive.tar.gz");
    write_test_tar_gz(
        &archive_path,
        "",
        &[("bin/java", &b"elf"[..]), ("release", &b"JAVA_HOME"[..])],
    );
    let target = dir.0.join("out");
    std::fs::create_dir_all(&target).expect("создание целевой папки");
    (dir, archive_path, target)
}

#[cfg(not(target_os = "windows"))]
mod install_staging {
    use super::super::{find_java_executable, install_java_archive, remove_archive_best_effort};
    use super::{assert_staged_install, staged_java_env, write_default_jdk_archive};
    use crate::test_support::{write_test_tar_gz, TempDir};

    #[tokio::test]
    async fn extracts_into_staging_then_moves_to_vendor_dir() {
        let (_dir, java_parent, archive_path) = staged_java_env("java_stage_ok");

        let exe = install_java_archive(&java_parent, &archive_path, "eclipse", None)
            .await
            .expect("установка Java через staging");

        assert_staged_install(&java_parent, &exe);
        assert!(
            !java_parent.join("staging_eclipse").exists(),
            "staging удаляется после установки"
        );
        assert!(!archive_path.exists(), "архив удаляется после установки");
    }

    #[tokio::test]
    async fn interrupted_staging_is_redone_and_never_treated_as_installed() {
        let (_dir, java_parent, archive_path) = staged_java_env("java_stage_break");
        let partial = java_parent
            .join("staging_eclipse")
            .join("jdk-21-partial")
            .join("bin");
        std::fs::create_dir_all(&partial).expect("создание частичной распаковки");
        std::fs::write(partial.join("java"), b"broken").expect("запись частичного файла");
        let foreign = java_parent.join("zulu").join("bin");
        std::fs::create_dir_all(&foreign).expect("создание чужой поставки");
        std::fs::write(foreign.join("java"), b"zulu").expect("запись java zulu");

        assert!(
            find_java_executable(&java_parent.join("eclipse")).is_err(),
            "частичная распаковка и чужие поставки не считаются установленной Java"
        );

        let exe = install_java_archive(&java_parent, &archive_path, "eclipse", None)
            .await
            .expect("повторная установка после обрыва");

        assert_staged_install(&java_parent, &exe);
        assert!(
            !java_parent.join("staging_eclipse").exists(),
            "staging пересоздаётся с нуля"
        );
        assert!(
            java_parent.join("zulu").join("bin").join("java").exists(),
            "чужая поставка не трогается"
        );
    }

    #[tokio::test]
    async fn distributions_of_same_major_version_resolve_to_own_trees() {
        let dir = TempDir::new("java_stage_dist");
        let java_parent = dir.0.join("17");
        for vendor in ["zulu", "temurin"] {
            let bin = java_parent.join(vendor).join("bin");
            std::fs::create_dir_all(&bin).expect("создание поставки");
            std::fs::write(bin.join("java"), b"exe").expect("запись java");
        }

        let zulu = find_java_executable(&java_parent.join("zulu")).expect("поиск zulu");
        let temurin = find_java_executable(&java_parent.join("temurin")).expect("поиск temurin");

        assert_eq!(zulu, java_parent.join("zulu").join("bin").join("java"));
        assert_eq!(
            temurin,
            java_parent.join("temurin").join("bin").join("java")
        );
    }

    #[tokio::test]
    async fn reinstall_replaces_existing_vendor_tree() {
        let (_dir, java_parent, archive_path) = staged_java_env("java_stage_replace");
        let broken = java_parent.join("eclipse");
        std::fs::create_dir_all(&broken).expect("создание битой установки");
        std::fs::write(broken.join("junk"), b"old").expect("запись мусора");

        let exe = install_java_archive(&java_parent, &archive_path, "eclipse", None)
            .await
            .expect("переустановка поверх битой Java");

        assert_staged_install(&java_parent, &exe);
        assert!(
            !broken.join("junk").exists(),
            "старое дерево не должно оставаться"
        );
    }

    #[tokio::test]
    async fn corrupt_archive_is_removed_so_retry_downloads_again() {
        let (_dir, java_parent, archive_path) = staged_java_env("java_stage_corrupt");
        let mut bytes = std::fs::read(&archive_path).expect("чтение архива");
        bytes.truncate(20);
        std::fs::write(&archive_path, &bytes).expect("запись обрезанного архива");

        let result = install_java_archive(&java_parent, &archive_path, "eclipse", None).await;

        assert!(result.is_err(), "обрезанный архив должен ломать установку");
        assert!(
            !archive_path.exists(),
            "битый архив удаляется, чтобы повторная попытка скачала его заново"
        );

        write_default_jdk_archive(&archive_path);
        let exe = install_java_archive(&java_parent, &archive_path, "eclipse", None)
            .await
            .expect("повторная установка после перекачки");
        assert_staged_install(&java_parent, &exe);
    }

    #[tokio::test]
    async fn jdk_root_is_chosen_by_java_executable_not_alphabetical_order() {
        let (_dir, java_parent, archive_path) = staged_java_env("java_stage_multiroot");
        write_test_tar_gz(
            &archive_path,
            "",
            &[
                ("aaa/bin/tool", b"tool"),
                ("aaa/release", b"OLD"),
                ("zzz/bin/java", b"elf"),
                ("zzz/release", b"JAVA_HOME"),
            ],
        );

        let exe = install_java_archive(&java_parent, &archive_path, "eclipse", None)
            .await
            .expect("корень с bin/java должен выбираться независимо от имени");

        assert_staged_install(&java_parent, &exe);
    }

    #[tokio::test]
    async fn archive_without_java_fails_without_touching_existing_install() {
        let (_dir, java_parent, archive_path) = staged_java_env("java_stage_nojava");
        let installed = java_parent.join("eclipse").join("bin");
        std::fs::create_dir_all(&installed).expect("создание рабочей установки");
        std::fs::write(installed.join("java"), b"working").expect("запись java");
        write_test_tar_gz(
            &archive_path,
            "",
            &[("jdk/bin/readme", b"no java"), ("jdk/release", b"JDK")],
        );

        let result = install_java_archive(&java_parent, &archive_path, "eclipse", None).await;

        assert!(result.is_err(), "архив без bin/java не должен ставиться");
        assert_eq!(
            std::fs::read(installed.join("java")).expect("чтение рабочей Java"),
            b"working",
            "предыдущая установка не должна удаляться до проверки распаковки"
        );
        assert!(
            !archive_path.exists(),
            "неудачная установка не оставляет архив для повторного использования"
        );
    }

    #[tokio::test]
    async fn archive_removal_failure_does_not_fail_install() {
        let dir = TempDir::new("java_stage_rmfail");
        let archive_dir = dir.0.join("archive.tar.gz");
        std::fs::create_dir(&archive_dir).expect("каталог вместо файла архива");

        remove_archive_best_effort(&archive_dir).await;

        assert!(
            archive_dir.exists(),
            "best-effort удаление не должно паниковать или удалять каталог"
        );
    }
}

#[cfg(target_os = "windows")]
mod install_staging {
    use super::super::install_java_archive;
    use crate::test_support::{write_test_zip, TempDir};

    #[tokio::test]
    async fn extracts_into_staging_then_moves_to_vendor_dir() {
        let dir = TempDir::new("java_stage_ok_win");
        let java_parent = dir.0.join("21");
        std::fs::create_dir_all(&java_parent).expect("создание папки версии Java");
        let archive_path = java_parent.join("archive.zip");
        write_test_zip(
            &archive_path,
            &[
                ("jdk-21-test/bin/java", b"exe"),
                ("jdk-21-test/release", b"JAVA_HOME"),
            ],
        );

        let exe = install_java_archive(&java_parent, &archive_path, "eclipse", None)
            .await
            .expect("установка Java через staging");

        assert_eq!(exe, java_parent.join("eclipse").join("bin").join("java"));
        assert!(
            !java_parent.join("staging_eclipse").exists(),
            "staging удаляется после установки"
        );
        assert!(!archive_path.exists(), "архив удаляется после установки");
    }
}

#[cfg(not(target_os = "windows"))]
mod archive_limits {
    use super::super::extract_archive_with_limit;
    use super::extract_env;

    #[test]
    fn tar_extract_writes_entries_within_limit() {
        let (_dir, archive_path, target) = extract_env("ok");

        extract_archive_with_limit(&archive_path, &target, 1 << 20).expect("распаковка в лимите");

        assert_eq!(
            std::fs::read(target.join("bin").join("java")).expect("чтение java"),
            b"elf"
        );
        assert_eq!(
            std::fs::read(target.join("release")).expect("чтение release"),
            b"JAVA_HOME"
        );
    }

    #[test]
    fn tar_extract_stops_when_total_size_exceeds_limit() {
        let (_dir, archive_path, target) = extract_env("limit");

        let result = extract_archive_with_limit(&archive_path, &target, 4);
        assert!(result.is_err(), "превышение лимита должно давать ошибку");
        assert!(
            !target.join("release").exists(),
            "записи сверх лимита не должны распаковываться"
        );
    }
}

#[test]
fn adoptium_os_maps_internal_names_to_api_values() {
    assert_eq!(adoptium_os("osx"), "mac");
    assert_eq!(adoptium_os("windows"), "windows");
    assert_eq!(adoptium_os("linux"), "linux");
}

#[test]
fn java_version_table_covers_known_minecraft_eras() {
    assert_eq!(get_java_version("1.8.9"), "8");
    assert_eq!(get_java_version("1.12.2"), "8");
    assert_eq!(get_java_version("1.16.5"), "8");
    assert_eq!(get_java_version("1.17"), "17");
    assert_eq!(get_java_version("1.18.2"), "17");
    assert_eq!(get_java_version("1.20.4"), "17");
    assert_eq!(get_java_version("1.20.5"), "21");
    assert_eq!(get_java_version("1.21.1"), "21");
    assert_eq!(get_java_version("1.21.8"), "21");
    assert_eq!(get_java_version("26.1"), "25");
    assert_eq!(get_java_version("26.2"), "25");
}

fn version_manifest_json(java_version: Option<&str>) -> String {
    let java_version = java_version
        .map(|value| format!(r#","javaVersion": {value}"#))
        .unwrap_or_default();
    format!(
        r#"{{
                "id": "26.2",
                "downloads": {{"client": {{"sha1": "", "size": 0, "url": ""}}}},
                "libraries": [],
                "assetIndex": {{"id": "x", "sha1": "", "size": 0, "url": "", "totalSize": 0}},
                "assets": "x",
                "mainClass": "net.minecraft.client.main.Main"{java_version}
            }}"#
    )
}

#[test]
fn manifest_java_version_is_parsed() {
    let manifest: VersionDetailsManifest = serde_json::from_str(&version_manifest_json(Some(
        r#"{"component": "java-runtime-epsilon", "majorVersion": 25}"#,
    )))
    .unwrap();

    let java_version = manifest.java_version.unwrap();
    assert_eq!(java_version.major_version, 25);
    assert_eq!(java_version.component, "java-runtime-epsilon");
}

#[test]
fn manifest_without_java_version_defaults_to_none() {
    let manifest: VersionDetailsManifest =
        serde_json::from_str(&version_manifest_json(None)).unwrap();

    assert!(manifest.java_version.is_none());
}
