use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::{
    download_file_limited, download_file_with_hooks, write_stream_to_atomic, DownloadHooks,
};
use crate::test_support::{lock_bandwidth_tests, part_files_in, MockEnv};
use crate::utils::http::http_client;

const MAX_SEND_ATTEMPTS: usize = 10;

async fn send_until_response(url: &str) -> Result<reqwest::Response, reqwest::Error> {
    let client = http_client();
    let mut attempts_left = MAX_SEND_ATTEMPTS;
    loop {
        match client.get(url).send().await {
            Ok(response) => return Ok(response),
            Err(error) => {
                attempts_left -= 1;
                if attempts_left == 0 {
                    return Err(error);
                }
            }
        }
    }
}

#[tokio::test]
async fn broken_stream_deletes_part_and_keeps_dest_absent() {
    let MockEnv { dir, mut server } = MockEnv::acquire("broken_stream").await;
    server
        .mock("GET", "/big-file")
        .with_status(200)
        .with_chunked_body(|writer| {
            writer.write_all(b"partial bytes")?;
            Err(std::io::Error::other("соединение оборвано"))
        })
        .create_async()
        .await;

    let dest = dir.root().join("downloads").join("big-file.bin");
    let url = format!("{}/big-file", server.url());
    let response = send_until_response(&url)
        .await
        .expect("запрос к серверу")
        .error_for_status()
        .expect("статус 200");

    let result = write_stream_to_atomic(response, &dest, &url).await;

    assert!(result.is_err(), "оборванный поток должен возвращать ошибку");
    assert!(!dest.exists(), "файл назначения не должен появиться");
    assert!(
        part_files_in(dest.parent().unwrap()).is_empty(),
        "part-файл должен быть удалён"
    );
}

#[tokio::test]
async fn full_stream_writes_file_without_part_leftover() {
    let MockEnv { dir, mut server } = MockEnv::acquire("full_stream").await;
    server
        .mock("GET", "/small-file")
        .with_status(200)
        .with_body("complete body")
        .create_async()
        .await;

    let dest = dir.root().join("downloads").join("small-file.bin");
    let url = format!("{}/small-file", server.url());
    let response = http_client()
        .get(&url)
        .send()
        .await
        .expect("запрос к серверу")
        .error_for_status()
        .expect("статус 200");

    let written = write_stream_to_atomic(response, &dest, &url)
        .await
        .expect("успешная загрузка");

    assert_eq!(written, "complete body".len() as u64);
    assert_eq!(
        std::fs::read(&dest).expect("файл назначения"),
        b"complete body"
    );
    assert!(
        part_files_in(dest.parent().unwrap()).is_empty(),
        "part-файла быть не должно"
    );
}

#[tokio::test]
async fn oversized_stream_errors_without_dest() {
    let MockEnv { dir, mut server } = MockEnv::acquire("size_limited").await;
    server
        .mock("GET", "/oversized.bin")
        .with_status(200)
        .with_body("0123456789")
        .create_async()
        .await;

    let dest = dir.root().join("downloads").join("oversized.bin");
    let url = format!("{}/oversized.bin", server.url());

    let result = download_file_limited(&url, &dest, Some(4)).await;

    assert!(result.is_err(), "поток сверх лимита должен обрываться");
    assert!(!dest.exists(), "файл назначения не должен появиться");
    assert!(
        part_files_in(dest.parent().unwrap()).is_empty(),
        "part-файл должен быть удалён"
    );
}

#[tokio::test]
async fn failed_download_keeps_existing_dest_bytes() {
    let MockEnv { dir, mut server } = MockEnv::acquire("failed_keeps_dest").await;
    server
        .mock("GET", "/broken.bin")
        .with_status(200)
        .with_chunked_body(|writer| {
            writer.write_all(b"partial bytes")?;
            Err(std::io::Error::other("соединение оборвано"))
        })
        .create_async()
        .await;

    let dest = dir.root().join("downloads").join("broken.bin");
    tokio::fs::create_dir_all(dest.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(&dest, b"working bytes").await.unwrap();
    let url = format!("{}/broken.bin", server.url());

    let result = download_file_limited(&url, &dest, None).await;

    assert!(result.is_err(), "оборванная загрузка должна вернуть ошибку");
    assert_eq!(
        tokio::fs::read(&dest).await.unwrap(),
        b"working bytes",
        "прежний файл должен остаться нетронутым при сбое сети"
    );
    assert!(
        part_files_in(dest.parent().unwrap()).is_empty(),
        "part-файл должен быть удалён"
    );
}

#[tokio::test]
async fn dest_directory_fails_without_part_leftover() {
    let MockEnv { dir, mut server } = MockEnv::acquire("dest_dir_fail").await;
    server
        .mock("GET", "/blocked.bin")
        .with_status(200)
        .with_body("fresh bytes")
        .create_async()
        .await;

    let dest = dir.root().join("downloads").join("blocked.bin");
    tokio::fs::create_dir_all(&dest).await.unwrap();
    let url = format!("{}/blocked.bin", server.url());

    let result = download_file_limited(&url, &dest, None).await;

    assert!(
        result.is_err(),
        "переименование поверх каталога должно давать ошибку, а не молчаливый Ok"
    );
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Не удалось переместить"),
        "ошибка должна объяснять, что файл не удалось переместить"
    );
    assert!(
        part_files_in(dest.parent().unwrap()).is_empty(),
        "part-файл должен быть удалён при сбое rename"
    );
}

#[tokio::test]
async fn existing_dest_file_is_replaced_not_skipped() {
    let MockEnv { dir, mut server } = MockEnv::acquire("dest_replace").await;
    server
        .mock("GET", "/replaced.bin")
        .with_status(200)
        .with_body("fresh bytes")
        .create_async()
        .await;

    let dest = dir.root().join("downloads").join("replaced.bin");
    tokio::fs::create_dir_all(dest.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(&dest, b"stale bytes").await.unwrap();
    let url = format!("{}/replaced.bin", server.url());

    download_file_limited(&url, &dest, None)
        .await
        .expect("существующий файл перекачивается, а не пропускается");

    assert_eq!(tokio::fs::read(&dest).await.unwrap(), b"fresh bytes");
    assert!(part_files_in(dest.parent().unwrap()).is_empty());
}

#[tokio::test]
async fn stalled_stream_errors_by_read_timeout() {
    let _bandwidth_lock = lock_bandwidth_tests().await;
    let MockEnv { dir, mut server } = MockEnv::acquire("stalled_stream").await;
    server
        .mock("GET", "/stalled-file")
        .with_status(200)
        .with_chunked_body(|writer| {
            writer.write_all(b"partial bytes")?;
            std::thread::sleep(std::time::Duration::from_secs(2));
            Ok(())
        })
        .create_async()
        .await;

    let dest = dir.root().join("downloads").join("stalled.bin");
    let url = format!("{}/stalled-file", server.url());
    let client = crate::utils::http::base_client_builder()
        .read_timeout(std::time::Duration::from_millis(300))
        .build()
        .expect("клиент с коротким read_timeout");
    let response = client
        .get(&url)
        .send()
        .await
        .expect("запрос к серверу")
        .error_for_status()
        .expect("статус 200");

    let started = std::time::Instant::now();
    let result = write_stream_to_atomic(response, &dest, &url).await;
    let elapsed = started.elapsed();

    assert!(
        result.is_err(),
        "зависший после начала тела поток должен обрываться по read_timeout"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "ошибка должна приходить по таймауту чтения, а не после паузы сервера: {elapsed:?}"
    );
    assert!(!dest.exists(), "файл назначения не должен появиться");
    assert!(
        part_files_in(dest.parent().unwrap()).is_empty(),
        "part-файл должен быть удалён"
    );
}

#[tokio::test]
async fn cancel_flag_set_before_start_aborts_stream_and_cleans_part() {
    let MockEnv { dir, mut server } = MockEnv::acquire("cancel_flag_abort").await;
    server
        .mock("GET", "/cancel.bin")
        .with_status(200)
        .with_body("downloaded bytes")
        .create_async()
        .await;

    let cancel = AtomicBool::new(true);
    let hooks = DownloadHooks {
        cancel: Some(&cancel),
        on_progress: None,
    };

    let dest = dir.root().join("downloads").join("cancel.bin");
    let url = format!("{}/cancel.bin", server.url());
    let result = download_file_with_hooks(&url, &dest, hooks).await;

    let error = result.expect_err("выставленный флаг отмены должен прерывать скачивание");
    assert!(
        error.to_string().contains("Загрузка отменена"),
        "ошибка должна сообщать об отмене: {error}"
    );
    assert!(!dest.exists(), "файл назначения не должен появиться");
    assert!(
        part_files_in(dest.parent().unwrap()).is_empty(),
        "part-файл должен быть удалён"
    );
}

#[tokio::test]
async fn cancel_flag_set_by_progress_aborts_mid_stream() {
    let MockEnv { dir, mut server } = MockEnv::acquire("cancel_mid_stream").await;
    let cancel = Arc::new(AtomicBool::new(false));
    let server_flag = Arc::clone(&cancel);
    server
        .mock("GET", "/mid-cancel.bin")
        .with_status(200)
        .with_chunked_body(move |writer| {
            writer.write_all(&[7u8; 32])?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while !server_flag.load(Ordering::Relaxed) && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            writer.write_all(&[9u8; 32])?;
            Ok(())
        })
        .create_async()
        .await;

    let progress_set_flag = |downloaded: u64, _total: u64| {
        if downloaded > 0 {
            cancel.store(true, Ordering::Relaxed);
        }
    };
    let hooks = DownloadHooks {
        cancel: Some(cancel.as_ref()),
        on_progress: Some(&progress_set_flag),
    };

    let dest = dir.root().join("downloads").join("mid-cancel.bin");
    let url = format!("{}/mid-cancel.bin", server.url());
    let result = download_file_with_hooks(&url, &dest, hooks).await;

    let error = result.expect_err("отмена после первого чанка должна прерывать поток");
    assert!(
        error.to_string().contains("Загрузка отменена"),
        "ошибка должна сообщать об отмене: {error}"
    );
    assert!(!dest.exists(), "файл назначения не должен появиться");
    assert!(
        part_files_in(dest.parent().unwrap()).is_empty(),
        "part-файл должен быть удалён"
    );
}

#[tokio::test]
async fn download_without_hooks_keeps_previous_behavior() {
    let MockEnv { dir, mut server } = MockEnv::acquire("no_hooks_ok").await;
    server
        .mock("GET", "/plain.bin")
        .with_status(200)
        .with_body("plain body")
        .create_async()
        .await;

    let dest = dir.root().join("downloads").join("plain.bin");
    let url = format!("{}/plain.bin", server.url());

    download_file_limited(&url, &dest, None)
        .await
        .expect("загрузка без хуков");

    assert_eq!(
        std::fs::read(&dest).expect("файл назначения"),
        b"plain body"
    );
    assert!(part_files_in(dest.parent().unwrap()).is_empty());
}

mod download_xml_tests {
    use super::{download_xml, XML_BODY_LIMIT};
    use crate::utils::errors::LauncherError;
    use mockito::Server;
    use serde::Deserialize;

    #[derive(Deserialize, Debug)]
    struct EmptyXml {}

    #[tokio::test]
    async fn oversized_xml_body_is_rejected() {
        let mut server = Server::new_async().await;
        let padding = "x".repeat(XML_BODY_LIMIT as usize);
        server
            .mock("GET", "/meta.xml")
            .with_status(200)
            .with_body(format!("<a>{padding}</a>"))
            .create_async()
            .await;

        let result = download_xml::<EmptyXml>(&format!("{}/meta.xml", server.url())).await;

        let error = result.expect_err("XML сверх лимита должен отклоняться");
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::SizeLimit(_))
            ),
            "ожидался SizeLimit: {error}"
        );
        assert!(
            error.to_string().contains("ожидалось не более 16777216"),
            "ошибка должна называть лимит: {error}"
        );
    }

    #[tokio::test]
    async fn small_xml_body_parses() {
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/meta.xml")
            .with_status(200)
            .with_body("<a><b>1</b></a>")
            .create_async()
            .await;

        #[derive(Deserialize, PartialEq, Debug)]
        struct Doc {
            b: u32,
        }

        let doc: Doc = download_xml(&format!("{}/meta.xml", server.url()))
            .await
            .expect("маленький XML разбирается");

        assert_eq!(doc.b, 1);
    }
}

mod download_and_verify_tests {
    use anyhow::Result;

    use super::download_and_verify_with;
    use crate::test_support::{part_files_in, sha1_hex, LauncherDirGuard};

    #[tokio::test]
    async fn failed_fetch_keeps_existing_file_with_precheck() {
        let dir = LauncherDirGuard::acquire("verify_fetch_fail").await;
        let dest = dir.root().join("mods").join("a.jar");
        tokio::fs::create_dir_all(dest.parent().unwrap())
            .await
            .unwrap();
        let good = b"working jar";
        tokio::fs::write(&dest, good).await.unwrap();

        let result: Result<bool> = download_and_verify_with(
            &dest,
            Some(&sha1_hex(b"new jar")),
            true,
            |path| async move {
                let _ = path;
                Err(anyhow::anyhow!("сеть оборвалась"))
            },
        )
        .await;

        assert!(result.is_err(), "сбой сети должен возвращать ошибку");
        assert_eq!(
            tokio::fs::read(&dest).await.unwrap(),
            good,
            "прежний рабочий файл должен остаться на месте при оборванной загрузке"
        );
        assert!(
            part_files_in(dest.parent().unwrap()).is_empty(),
            "staging-файл должен быть убран"
        );
    }

    #[tokio::test]
    async fn failed_verify_keeps_existing_file_and_removes_staging() {
        let dir = LauncherDirGuard::acquire("verify_hash_fail").await;
        let dest = dir.root().join("mods").join("a.jar");
        tokio::fs::create_dir_all(dest.parent().unwrap())
            .await
            .unwrap();
        tokio::fs::write(&dest, b"working jar").await.unwrap();

        let result: Result<bool> = download_and_verify_with(
            &dest,
            Some(&sha1_hex(b"expected content")),
            true,
            |path| async move {
                tokio::fs::write(&path, b"corrupted content").await?;
                Ok(())
            },
        )
        .await;

        assert!(
            result.is_err(),
            "несовпадение хеша должно возвращать ошибку"
        );
        assert_eq!(
            tokio::fs::read(&dest).await.unwrap(),
            b"working jar",
            "хеш-мисматч не должен трогать существующий файл"
        );
        assert!(part_files_in(dest.parent().unwrap()).is_empty());
    }

    #[tokio::test]
    async fn uppercase_expected_hash_skips_download_on_precheck() {
        let dir = LauncherDirGuard::acquire("verify_uppercase").await;
        let dest = dir.root().join("mods").join("a.jar");
        tokio::fs::create_dir_all(dest.parent().unwrap())
            .await
            .unwrap();
        let content = b"stable content";
        tokio::fs::write(&dest, content).await.unwrap();

        let uppercase = sha1_hex(content).to_uppercase();
        let downloaded =
            download_and_verify_with(&dest, Some(&uppercase), true, |path| async move {
                tokio::fs::write(&path, b"should not be written").await?;
                Ok(())
            })
            .await
            .expect("uppercase-хеш должен совпадать без учёта регистра");

        assert!(
            !downloaded,
            "файл с совпадающим uppercase-хешем не перекачивается"
        );
        assert_eq!(tokio::fs::read(&dest).await.unwrap(), content);
    }

    #[tokio::test]
    async fn successful_update_replaces_content_through_staging() {
        let dir = LauncherDirGuard::acquire("verify_update_ok").await;
        let dest = dir.root().join("mods").join("a.jar");
        tokio::fs::create_dir_all(dest.parent().unwrap())
            .await
            .unwrap();
        tokio::fs::write(&dest, b"old jar").await.unwrap();

        let new_content = b"new jar";
        let downloaded = download_and_verify_with(
            &dest,
            Some(&sha1_hex(new_content)),
            true,
            |path| async move {
                tokio::fs::write(&path, new_content).await?;
                Ok(())
            },
        )
        .await
        .expect("обновление");

        assert!(downloaded);
        assert_eq!(tokio::fs::read(&dest).await.unwrap(), new_content);
        assert!(
            part_files_in(dest.parent().unwrap()).is_empty(),
            "staging переименовывается в dest"
        );
    }

    #[tokio::test]
    async fn failed_rename_removes_staging_file() {
        let dir = LauncherDirGuard::acquire("verify_rename_fail").await;
        let dest = dir.root().join("mods").join("a.jar");
        tokio::fs::create_dir_all(&dest).await.unwrap();

        let result: Result<bool> = download_and_verify_with(
            &dest,
            Some(&sha1_hex(b"new jar")),
            true,
            |path| async move {
                tokio::fs::write(&path, b"new jar").await?;
                Ok(())
            },
        )
        .await;

        assert!(
            result.is_err(),
            "переименовать файл в директорию нельзя — должна быть ошибка"
        );
        assert!(
            part_files_in(dest.parent().unwrap()).is_empty(),
            "staging-файл должен удаляться при сбое финального rename"
        );
    }
}

mod part_cleanup_tests {
    use super::cleanup_part_files;
    use crate::test_support::TempDir;

    #[test]
    fn cleanup_removes_only_part_files_recursively() {
        let dir = TempDir::new("part_cleanup");
        std::fs::create_dir_all(dir.0.join("mods")).unwrap();
        std::fs::create_dir_all(dir.0.join("libraries/com")).unwrap();
        let unique_part = dir.0.join("mods/a.jar.4242.7.part");
        std::fs::write(&unique_part, b"partial").unwrap();
        std::fs::write(dir.0.join("libraries/com/b.part"), b"partial").unwrap();
        std::fs::write(dir.0.join("mods/keep.jar"), b"jar").unwrap();
        std::fs::write(dir.0.join("root.txt"), b"txt").unwrap();

        let removed = cleanup_part_files(&dir.0);

        assert_eq!(
            removed, 2,
            "удаляются оба .part-файла на любой глубине, включая уникальные имена"
        );
        assert!(!unique_part.exists());
        assert!(!dir.0.join("libraries/com/b.part").exists());
        assert!(dir.0.join("mods/keep.jar").exists());
        assert!(dir.0.join("root.txt").exists());
    }

    #[test]
    fn cleanup_on_missing_root_is_noop() {
        assert_eq!(
            cleanup_part_files(&std::env::temp_dir().join("limacina-missing-part-root")),
            0
        );
    }
}

mod write_atomic_tests {
    use super::{write_atomic, write_atomic_sync};
    use crate::test_support::{part_files_in, TempDir};

    #[tokio::test]
    async fn async_write_creates_file_without_part_leftover() {
        let dir = TempDir::new("write_atomic_async");
        let dest = dir.0.join("data.bin");

        write_atomic(&dest, b"payload")
            .await
            .expect("атомарная запись");

        assert_eq!(std::fs::read(&dest).unwrap(), b"payload");
        assert!(part_files_in(dir.0.as_path()).is_empty());
    }

    #[tokio::test]
    async fn async_write_replaces_existing_content() {
        let dir = TempDir::new("write_atomic_replace");
        let dest = dir.0.join("data.bin");
        std::fs::write(&dest, b"old").unwrap();

        write_atomic(&dest, b"new").await.expect("перезапись");

        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        assert!(part_files_in(dir.0.as_path()).is_empty());
    }

    #[test]
    fn sync_write_creates_file_without_part_leftover() {
        let dir = TempDir::new("write_atomic_sync");
        let dest = dir.0.join("data.bin");

        write_atomic_sync(&dest, b"sync payload").expect("синхронная атомарная запись");

        assert_eq!(std::fs::read(&dest).unwrap(), b"sync payload");
        assert!(part_files_in(dir.0.as_path()).is_empty());
    }

    #[tokio::test]
    async fn write_into_missing_dir_fails_without_part_leftover() {
        let dir = TempDir::new("write_atomic_missing_dir");
        let dest = dir.0.join("no/such/dir/data.bin");

        let error = write_atomic(&dest, b"data")
            .await
            .expect_err("запись в несуществующий каталог должна падать");

        assert!(
            error.to_string().contains("Не удалось"),
            "ошибка должна объяснять проблему: {error}"
        );
        assert!(part_files_in(dir.0.as_path()).is_empty());
        assert!(!dest.exists());
    }
}

mod private_write_tests {
    use super::write_atomic_sync_private;
    use crate::test_support::{part_files_in, TempDir};

    #[test]
    fn private_write_replaces_existing_file_without_part_leftover() {
        let dir = TempDir::new("private_write");
        let dest = dir.0.join("secret.json");
        std::fs::write(&dest, b"old").unwrap();

        write_atomic_sync_private(&dest, b"new").expect("приватная запись");

        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        assert!(part_files_in(dir.0.as_path()).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn private_write_sets_owner_only_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("private_mode");
        let dest = dir.0.join("secret.json");

        write_atomic_sync_private(&dest, b"data").expect("приватная запись");

        let mode = std::fs::metadata(&dest).unwrap().permissions().mode();
        assert_eq!(
            mode & 0o777,
            0o600,
            "файл должен быть доступен только владельцу"
        );
    }
}

mod write_atomic_race_tests {
    use super::{part_path, write_atomic, write_atomic_sync};
    use crate::test_support::{part_files_in, TempDir};
    use serde_json::Value;

    #[tokio::test]
    async fn concurrent_writes_to_same_dest_keep_content_complete() {
        let dir = TempDir::new("atomic_race");
        let dest = dir.0.join("state.json");

        for round in 0..5u32 {
            let mut handles = Vec::new();
            for writer in 0..16u32 {
                let dest = dest.clone();
                handles.push(tokio::spawn(async move {
                    let payload = format!(
                        "{{\"round\": {round}, \"writer\": {writer}, \"filler\": \"{}\"}}",
                        "x".repeat(2048)
                    );
                    write_atomic(&dest, payload.as_bytes()).await
                }));
            }
            for handle in handles {
                handle
                    .await
                    .expect("задача записи")
                    .expect("параллельная атомарная запись");
            }

            let raw = std::fs::read_to_string(&dest).expect("итоговый файл");
            let parsed: Value =
                serde_json::from_str(&raw).expect("файл не должен быть torn-результатом гонки");
            assert_eq!(
                parsed["round"], round,
                "контент должен быть целиком из текущего раунда записей"
            );
        }

        assert!(
            part_files_in(dest.parent().expect("родительская директория")).is_empty(),
            "временных .part-файлов оставаться не должно"
        );
    }

    #[test]
    fn part_paths_are_unique_per_call() {
        let dest = std::path::Path::new("dir/file.jar");
        assert_ne!(
            part_path(dest),
            part_path(dest),
            "каждая запись должна получать собственное временное имя"
        );
    }

    #[tokio::test]
    async fn failed_rename_leaves_no_part_file() {
        let dir = TempDir::new("atomic_rename_fail");
        let dest = dir.0.join("state.json");
        std::fs::create_dir_all(&dest).expect("директория-заглушка на месте назначения");

        let result = write_atomic(&dest, b"payload").await;

        assert!(result.is_err(), "запись поверх директории должна падать");
        assert!(
            part_files_in(dir.0.as_path()).is_empty(),
            "неудачная запись не должна оставлять .part-файл"
        );
    }

    #[test]
    fn failed_sync_rename_leaves_no_part_file() {
        let dir = TempDir::new("atomic_sync_rename_fail");
        let dest = dir.0.join("state.json");
        std::fs::create_dir_all(&dest).expect("директория-заглушка на месте назначения");

        let result = write_atomic_sync(&dest, b"payload");

        assert!(result.is_err(), "запись поверх директории должна падать");
        assert!(
            part_files_in(dir.0.as_path()).is_empty(),
            "неудачная запись не должна оставлять .part-файл"
        );
    }
}

mod download_json_tests {
    use super::download_json;
    use crate::test_support::TempDir;
    use mockito::Server;
    use serde_json::Value;

    #[tokio::test]
    async fn download_json_refetches_once_after_corrupt_cache() {
        let dir = TempDir::new("json_refetch");
        let dest = dir.0.join("manifest.json");
        std::fs::write(&dest, "{ not json").expect("битый кэш манифеста");

        let mut server = Server::new_async().await;
        server
            .mock("GET", "/manifest.json")
            .with_status(200)
            .with_body(r#"{"version":1}"#)
            .create_async()
            .await;

        let parsed: Value = download_json(Some(&format!("{}/manifest.json", server.url())), &dest)
            .await
            .expect("битый кэш должен перекачаться один раз");

        assert_eq!(parsed["version"], 1);
        assert_eq!(
            std::fs::read_to_string(&dest).expect("кэш перезаписан"),
            r#"{"version":1}"#
        );
    }

    #[tokio::test]
    async fn download_json_errors_after_single_refetch_still_corrupt() {
        let dir = TempDir::new("json_refetch_fail");
        let dest = dir.0.join("manifest.json");

        let mut server = Server::new_async().await;
        let mock = server
            .mock("GET", "/manifest.json")
            .with_status(200)
            .with_body("still not json")
            .expect(2)
            .create_async()
            .await;

        let result: Result<Value, anyhow::Error> =
            download_json(Some(&format!("{}/manifest.json", server.url())), &dest).await;

        assert!(
            result.is_err(),
            "после одного refetch ошибка должна вернуться"
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn download_json_without_url_reports_corrupt_cache_without_refetch() {
        let dir = TempDir::new("json_no_url");
        let dest = dir.0.join("manifest.json");
        std::fs::write(&dest, "{ not json").expect("битый кэш манифеста");

        let result: Result<Value, anyhow::Error> = download_json(None, &dest).await;

        assert!(result.is_err());
        assert_eq!(
            std::fs::read_to_string(&dest).expect("файл без url не должен удаляться"),
            "{ not json"
        );
    }

    #[tokio::test]
    async fn download_json_counts_bytes_toward_bandwidth_limit() {
        use std::time::{Duration, Instant};

        use crate::test_support::lock_bandwidth_tests;
        use crate::utils::bandwidth::{acquire, set_limit};

        let _guard = lock_bandwidth_tests().await;
        set_limit(Some(8192));
        acquire(8192 * 1024).await;

        let dir = TempDir::new("json_bandwidth");
        let filler = "x".repeat(1024 * 1024);
        let body = format!("{{\"filler\": \"{filler}\"}}");
        let mut server = Server::new_async().await;
        server
            .mock("GET", "/manifest.json")
            .with_status(200)
            .with_body(body.clone())
            .create_async()
            .await;

        let start = Instant::now();
        let parsed: Value = download_json(
            Some(&format!("{}/manifest.json", server.url())),
            &dir.0.join("manifest.json"),
        )
        .await
        .expect("загрузка манифеста");
        let elapsed = start.elapsed();

        assert_eq!(
            parsed["filler"].as_str().expect("поле filler").len(),
            1024 * 1024,
            "манифест должен скачать целиком, без обрезки"
        );
        assert!(
            elapsed >= Duration::from_millis(100),
            "байты манифеста должны учитываться в лимите скорости: {elapsed:?}"
        );

        set_limit(None);
    }
}

mod write_and_sync_tests {
    use super::write_and_sync;
    use crate::test_support::TempDir;

    #[test]
    fn write_and_sync_writes_content_for_both_error_formats() {
        let dir = TempDir::new("write_and_sync_ok");
        for (name, chained) in [("chained.bin", true), ("plain.bin", false)] {
            let path = dir.0.join(name);
            let mut file = std::fs::File::create(&path).expect("создание файла");

            write_and_sync(&mut file, &path, b"payload", chained).expect("запись и sync");

            assert_eq!(std::fs::read(&path).expect("файл"), b"payload");
        }
    }

    #[test]
    fn write_and_sync_reports_path_when_write_fails() {
        let dir = TempDir::new("write_and_sync_fail");
        let path = dir.0.join("readonly.bin");
        std::fs::write(&path, b"").expect("исходный файл");
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .open(&path)
            .expect("открытие только на чтение");

        for chained in [true, false] {
            let error = write_and_sync(&mut file, &path, b"data", chained)
                .expect_err("запись в файл только на чтение должна падать");
            let message = error.to_string();
            assert!(
                message.contains("Не удалось записать файл"),
                "ошибка должна объяснять сбой записи: {message}"
            );
            assert!(
                message.contains(&format!("{path:?}")),
                "ошибка должна называть путь: {message}"
            );
        }
        assert_eq!(std::fs::read(&path).expect("файл"), b"");
    }
}
