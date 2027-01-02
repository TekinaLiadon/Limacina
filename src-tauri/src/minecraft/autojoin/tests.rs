use super::*;

use super::auto_join_args;

#[test]
fn quick_play_for_modern_versions() {
    assert_eq!(
        auto_join_args("play.example.com", "1.21.1"),
        vec![
            "--quickPlayMultiplayer".to_string(),
            "play.example.com".to_string()
        ]
    );
    assert_eq!(
        auto_join_args("play.example.com:25577", "1.20.3"),
        vec![
            "--quickPlayMultiplayer".to_string(),
            "play.example.com:25577".to_string()
        ]
    );
}

#[test]
fn legacy_server_args_for_old_versions() {
    assert_eq!(
        auto_join_args("play.example.com", "1.19.4"),
        vec!["--server".to_string(), "play.example.com".to_string()]
    );
    assert_eq!(
        auto_join_args("play.example.com:25577", "1.12.2"),
        vec![
            "--server".to_string(),
            "play.example.com".to_string(),
            "--port".to_string(),
            "25577".to_string()
        ]
    );
}

#[test]
fn quick_play_boundary_is_1_20_3() {
    assert_eq!(
        auto_join_args("play.example.com:25565", "1.20.2"),
        vec![
            "--server".to_string(),
            "play.example.com".to_string(),
            "--port".to_string(),
            "25565".to_string()
        ],
        "quick play появился только в 1.20.3 (снапшот 23w41a)"
    );
    assert_eq!(
        auto_join_args("play.example.com", "1.20"),
        vec!["--server".to_string(), "play.example.com".to_string()]
    );
    assert_eq!(
        auto_join_args("play.example.com", "1.20.3"),
        vec![
            "--quickPlayMultiplayer".to_string(),
            "play.example.com".to_string()
        ]
    );
    assert_eq!(
        auto_join_args("play.example.com", "1.20.13"),
        vec![
            "--quickPlayMultiplayer".to_string(),
            "play.example.com".to_string()
        ]
    );
}

#[test]
fn suffixed_versions_use_base_version_for_boundary() {
    assert_eq!(
        auto_join_args("play.example.com", "1.20.1-forge"),
        vec!["--server".to_string(), "play.example.com".to_string()]
    );
    assert_eq!(
        auto_join_args("play.example.com", "1.21.1-fabric0.16.9"),
        vec![
            "--quickPlayMultiplayer".to_string(),
            "play.example.com".to_string()
        ]
    );
    assert_eq!(
        auto_join_args("play.example.com", "1.20.3-forge-47.1.3"),
        vec![
            "--quickPlayMultiplayer".to_string(),
            "play.example.com".to_string()
        ],
        "форк-суффикс не должен опускать границу 1.20.3"
    );
}

#[test]
fn snapshots_decide_quick_play_by_year_and_week() {
    for old_snapshot in ["18w14a", "20w14a", "23w40a"] {
        assert_eq!(
            auto_join_args("play.example.com", old_snapshot),
            vec!["--server".to_string(), "play.example.com".to_string()],
            "снапшот {old_snapshot} старше 23w41a не знает quickPlay"
        );
    }
    for modern_snapshot in ["23w41a", "23w42a", "24w13a", "25w03a"] {
        assert_eq!(
            auto_join_args("play.example.com", modern_snapshot),
            vec![
                "--quickPlayMultiplayer".to_string(),
                "play.example.com".to_string()
            ],
            "снапшот {modern_snapshot} не старше 23w41a поддерживает quickPlay"
        );
    }
}

#[test]
fn unknown_version_formats_fall_back_to_legacy_args() {
    for unknown in [
        "1.19_deep_dark_experimental_snapshot",
        "experiment_snapshot_3",
        "w41a",
        "23W41A",
    ] {
        assert_eq!(
            auto_join_args("play.example.com", unknown),
            vec!["--server".to_string(), "play.example.com".to_string()],
            "неизвестный формат {unknown} должен уходить в legacy-ветку"
        );
    }
}

#[test]
fn empty_address_produces_no_args() {
    assert!(auto_join_args("", "1.21.1").is_empty());
    assert!(auto_join_args("   ", "1.19.4").is_empty());
}

#[test]
fn address_with_empty_port_strips_trailing_colon() {
    assert_eq!(
        auto_join_args("play.example.com:", "1.21.1"),
        vec![
            "--quickPlayMultiplayer".to_string(),
            "play.example.com".to_string()
        ]
    );
    assert_eq!(
        auto_join_args("play.example.com:", "1.12.2"),
        vec!["--server".to_string(), "play.example.com".to_string()]
    );
}

#[test]
fn ipv6_with_brackets_splits_host_and_port() {
    assert_eq!(
        auto_join_args("[::1]:25565", "1.21.1"),
        vec![
            "--quickPlayMultiplayer".to_string(),
            "[::1]:25565".to_string()
        ]
    );
    assert_eq!(
        auto_join_args("[2001:db8::1]", "1.12.2"),
        vec!["--server".to_string(), "2001:db8::1".to_string()]
    );
    assert_eq!(
        auto_join_args("[::1]:25565", "1.12.2"),
        vec![
            "--server".to_string(),
            "::1".to_string(),
            "--port".to_string(),
            "25565".to_string()
        ]
    );
}

#[test]
fn bare_ipv6_is_passed_verbatim_without_port() {
    assert_eq!(
        auto_join_args("::1", "1.21.1"),
        vec!["--quickPlayMultiplayer".to_string(), "::1".to_string()]
    );
    assert_eq!(
        auto_join_args("2001:db8::1:25565", "1.19.4"),
        vec!["--server".to_string(), "2001:db8::1:25565".to_string()]
    );
}

mod servers_dat_tests {
    use super::first_server_address;
    use crate::test_support::{write_servers_dat, ServersDatContainer, TempDir};

    #[test]
    fn reads_first_server_ip() {
        let dir = TempDir::new("servers_dat_ok");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Raw);

        assert_eq!(
            first_server_address(&dir.0).expect("чтение servers.dat"),
            Some("play.example.com:25565".to_string())
        );
    }

    #[test]
    fn reads_first_server_ip_from_gzip() {
        let dir = TempDir::new("servers_dat_gzip");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Gzip);

        assert_eq!(
            first_server_address(&dir.0).expect("чтение servers.dat"),
            Some("play.example.com:25565".to_string())
        );
    }

    #[test]
    fn reads_first_server_ip_from_zlib() {
        let dir = TempDir::new("servers_dat_zlib");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Zlib);

        assert_eq!(
            first_server_address(&dir.0).expect("чтение servers.dat"),
            Some("play.example.com:25565".to_string())
        );
    }

    #[test]
    fn garbage_file_is_error() {
        let dir = TempDir::new("servers_dat_garbage");
        std::fs::write(dir.0.join("servers.dat"), b"PK\x03\x04fake zip").expect("запись мусора");

        let err = first_server_address(&dir.0).expect_err("мусор должен дать ошибку");
        assert!(err.to_string().contains("Неизвестный формат"));
    }

    #[test]
    fn missing_servers_dat_is_none() {
        let dir = TempDir::new("servers_dat_missing");

        assert_eq!(first_server_address(&dir.0).expect("нет файла"), None);
    }

    #[test]
    fn corrupt_gzip_servers_dat_reports_inflate_error() {
        let dir = TempDir::new("servers_dat_corrupt_gzip");
        std::fs::write(dir.0.join("servers.dat"), [0x1f, 0x8b, 0x08]).expect("запись битого gzip");

        let error = first_server_address(&dir.0).expect_err("битый gzip должен дать ошибку");
        assert!(
            error.to_string().contains("Не удалось распаковать"),
            "ошибка должна называть распаковку: {error}"
        );
    }
}

mod inflate_tests {
    use super::inflate;
    use std::io::Read;
    use std::path::Path;

    struct FailingReader;

    impl Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "boom"))
        }
    }

    #[test]
    fn inflate_reads_all_bytes_from_reader() {
        let bytes = inflate(
            std::io::Cursor::new(b"payload".to_vec()),
            Path::new("servers.dat"),
        )
        .expect("чтение потока");

        assert_eq!(bytes, b"payload");
    }

    #[test]
    fn inflate_reports_path_and_source_error() {
        let error = inflate(FailingReader, Path::new("servers.dat"))
            .expect_err("сбой чтения должен возвращать ошибку");

        assert_eq!(
            error.to_string(),
            "Не удалось обработать манифест: Не удалось распаковать \"servers.dat\": boom"
        );
    }
}
