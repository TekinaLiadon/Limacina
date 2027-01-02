use super::{extract_zip_with_limit, MAX_EXTRACT_ENTRIES, MAX_EXTRACT_TOTAL_BYTES};
use crate::test_support::{write_test_zip, TempDir};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn prop_extract_zip_respects_total_size_boundary(
        files in prop::collection::vec(
            prop::collection::vec(any::<u8>(), 0..=64),
            0..=4,
        ),
        delta in -2i64..=2,
    ) {
        let total: u64 = files.iter().map(|file| file.len() as u64).sum();
        let limit = (total as i64 + delta).max(0) as u64;
        let dir = TempDir::new("zip_prop_limit");
        let archive_path = dir.0.join("archive.zip");
        let names: Vec<String> = (0..files.len())
            .map(|index| format!("nested/file-{index}.bin"))
            .collect();
        let entries: Vec<(&str, &[u8])> = names
            .iter()
            .zip(files.iter())
            .map(|(name, data)| (name.as_str(), data.as_slice()))
            .collect();
        write_test_zip(&archive_path, &entries);
        let target = dir.0.join("out");

        let result = extract_zip_with_limit(&archive_path, &target, limit);

        prop_assert!(
            result.is_ok() == (total <= limit),
            "итог {} байт при лимите {} дал {:?}",
            total,
            limit,
            result.err().map(|error| error.to_string())
        );
        if total <= limit {
            for (index, data) in files.iter().enumerate() {
                let extracted = std::fs::read(
                    target.join("nested").join(format!("file-{index}.bin")),
                )
                .expect("файл распакован");
                prop_assert_eq!(extracted.as_slice(), data.as_slice());
            }
        }
    }

    #[test]
    fn prop_extract_zip_never_writes_outside_target(
        depth in 1usize..=2,
        count in 1usize..=4,
        token in any::<u32>(),
    ) {
        let dir = TempDir::new("zip_prop_slip");
        let archive_path = dir.0.join("archive.zip");
        let mut names: Vec<String> = (0..count)
            .map(|index| {
                format!(
                    "{}escape-{token}-{index}.txt",
                    "../".repeat(depth)
                )
            })
            .collect();
        names.push("safe.txt".to_string());
        let mut payloads: Vec<Vec<u8>> = vec![b"escaped".to_vec(); count];
        payloads.push(b"safe".to_vec());
        let entries: Vec<(&str, &[u8])> = names
            .iter()
            .zip(payloads.iter())
            .map(|(name, data)| (name.as_str(), data.as_slice()))
            .collect();
        write_test_zip(&archive_path, &entries);
        let target = dir.0.join("out").join("nested");

        extract_zip_with_limit(&archive_path, &target, MAX_EXTRACT_TOTAL_BYTES)
            .expect("архив с traversal именами обрабатывается");

        for index in 0..count {
            let direct = dir.0.join(format!("escape-{token}-{index}.txt"));
            let through_out = dir
                .0
                .join("out")
                .join(format!("escape-{token}-{index}.txt"));
            prop_assert!(
                !direct.exists() && !through_out.exists(),
                "запись вышла за пределы цели: {:?} / {:?}",
                direct,
                through_out
            );
        }
        let safe = std::fs::read(target.join("safe.txt")).expect("безопасная запись");
        prop_assert_eq!(safe.as_slice(), b"safe");
    }
}

#[test]
fn extract_rejects_archive_with_too_many_entries() {
    let dir = TempDir::new("entries");
    let archive_path = dir.0.join("archive.zip");
    let names: Vec<String> = (0..=MAX_EXTRACT_ENTRIES)
        .map(|index| format!("entry-{index}.txt"))
        .collect();
    let entries: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), b"x".as_slice()))
        .collect();
    write_test_zip(&archive_path, &entries);
    let target = dir.0.join("out");

    let result = extract_zip_with_limit(&archive_path, &target, MAX_EXTRACT_TOTAL_BYTES);

    assert!(result.is_err(), "архив с лишними записями отклоняется");
    assert!(
        !target.join("entry-0.txt").exists(),
        "записи не распаковываются"
    );
}

#[test]
fn extract_writes_entries_within_limit() {
    let dir = TempDir::new("ok");
    let archive_path = dir.0.join("archive.zip");
    write_test_zip(
        &archive_path,
        &[("a.txt", b"alpha"), ("nested/b.txt", b"beta")],
    );
    let target = dir.0.join("out");

    extract_zip_with_limit(&archive_path, &target, MAX_EXTRACT_TOTAL_BYTES)
        .expect("распаковка в лимите");

    assert_eq!(
        std::fs::read(target.join("a.txt")).expect("чтение a.txt"),
        b"alpha"
    );
    assert_eq!(
        std::fs::read(target.join("nested").join("b.txt")).expect("чтение b.txt"),
        b"beta"
    );
}

#[test]
fn extract_stops_when_total_size_exceeds_limit() {
    let dir = TempDir::new("limit");
    let archive_path = dir.0.join("archive.zip");
    write_test_zip(&archive_path, &[("big.bin", &[0u8; 1024])]);
    let target = dir.0.join("out");

    let result = extract_zip_with_limit(&archive_path, &target, 16);
    assert!(result.is_err(), "превышение лимита должно дать ошибку");
    assert!(
        !target.join("big.bin").exists(),
        "запись не должна попасть в цель"
    );
}

#[test]
fn extract_skips_entries_with_traversal_names() {
    let dir = TempDir::new("zipslip");
    let archive_path = dir.0.join("archive.zip");
    write_test_zip(
        &archive_path,
        &[("../evil.txt", b"evil"), ("ok.txt", b"ok")],
    );
    let target = dir.0.join("out");

    extract_zip_with_limit(&archive_path, &target, MAX_EXTRACT_TOTAL_BYTES)
        .expect("архив с traversal-записью распаковывается без ошибки");

    assert!(!target.join("evil.txt").exists());
    assert!(
        !dir.0.join("evil.txt").exists(),
        "запись с .. не должна выйти за пределы цели"
    );
    assert_eq!(
        std::fs::read(target.join("ok.txt")).expect("безопасная запись извлекается"),
        b"ok"
    );
}
