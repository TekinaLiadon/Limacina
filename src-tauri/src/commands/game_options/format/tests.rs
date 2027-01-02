use super::{
    apply_options_version, client_data_version, merge_options, parse_options, parse_options_version,
};
use crate::test_support::{write_test_zip, TempDir};

#[test]
fn merge_replaces_owned_keys_and_keeps_others() {
    let existing = "version:3955\nfov:90.0\nmouseSensitivity:0.5\nlang:ru_ru\n";
    let options = super::GameOptions {
        fov: 110.0,
        gamma: 1.0,
        ..super::GameOptions::default()
    };

    let merged = merge_options(Some(existing), &options, false);

    assert!(merged.contains("fov:110"));
    assert!(merged.contains("gamma:1"));
    assert!(merged.contains("mouseSensitivity:0.5"));
    assert!(merged.contains("lang:ru_ru"));
    let version_line = merged
        .lines()
        .find(|l| l.starts_with("version:"))
        .expect("version сохранён");
    assert_eq!(version_line, "version:3955");
    assert_eq!(
        merged.lines().next().expect("порядок сохранён"),
        "version:3955"
    );
}

#[test]
fn merge_into_missing_file_omits_version() {
    let options = super::GameOptions::default();
    let merged = merge_options(None, &options, false);

    assert!(
        !merged.lines().any(|line| line.starts_with("version:")),
        "ключ version записывает сам Minecraft"
    );
    assert!(merged.contains("fov:70"));
    assert!(merged.contains("enableVsync:true"));
}

#[test]
fn merge_appends_missing_owned_keys() {
    let existing = "version:3955\nmouseSensitivity:0.5\n";
    let options = super::GameOptions::default();

    let merged = merge_options(Some(existing), &options, false);

    assert!(merged.contains("mouseSensitivity:0.5"));
    assert!(merged.contains("renderDistance:12"));
    assert!(merged.contains("version:3955"));
}

#[test]
fn merge_writes_normalized_fov_and_chat_codes() {
    let options = super::GameOptions {
        fov: 90.0,
        chat_visibility: "system".to_string(),
        ..super::GameOptions::default()
    };

    let merged = merge_options(None, &options, true);

    assert!(
        merged.contains("fov:0.5"),
        "современные версии хранят fov нормализованным"
    );
    assert!(merged.contains("chatVisibility:1"));

    let legacy = merge_options(None, &options, false);
    assert!(
        legacy.contains("fov:90"),
        "старые версии хранят fov в градусах"
    );
    assert!(legacy.contains("chatVisibility:1"));
}

#[test]
fn parse_reads_owned_keys_and_defaults_rest() {
    let content = "version:3955\nfov:0.5\ngamma:1.0\nrenderDistance:8\nsoundCategory_master:0.25\nchatVisibility:1\nresourcePacks:[\"vanilla\",\"file/Test.zip\"]\n";
    let options = parse_options(content, true);

    assert_eq!(options.fov, 90.0);
    assert_eq!(options.gamma, 1.0);
    assert_eq!(options.render_distance, 8);
    assert_eq!(options.sound_master, 0.25);
    assert_eq!(options.chat_visibility, "system");
    assert_eq!(options.resource_packs, vec!["file/Test.zip".to_string()]);
    assert_eq!(options.max_fps, 120);
    assert!(options.enable_vsync);
}

#[test]
fn parse_converts_normalized_fov_on_modern_versions() {
    assert_eq!(parse_options("fov:0.0\n", true).fov, 70.0);
    assert_eq!(parse_options("fov:0.5\n", true).fov, 90.0);
    assert_eq!(parse_options("fov:1.0\n", true).fov, 110.0);
    assert_eq!(parse_options("fov:-1.0\n", true).fov, 30.0);
    assert_eq!(
        parse_options("fov:5.0\n", true).fov,
        110.0,
        "выход за диапазон обрезается до 110"
    );
}

#[test]
fn parse_keeps_degrees_fov_on_legacy_versions() {
    assert_eq!(parse_options("fov:70\n", false).fov, 70.0);
    assert_eq!(parse_options("fov:90.0\n", false).fov, 90.0);
}

#[test]
fn parse_normalizes_clouds_and_chat_visibility() {
    let clouds = parse_options("renderClouds:True\n", true);
    assert_eq!(clouds.render_clouds, "true");

    let clouds_fast = parse_options("renderClouds:fast\n", true);
    assert_eq!(clouds_fast.render_clouds, "fast");

    let clouds_unknown = parse_options("renderClouds:enabled\n", true);
    assert_eq!(clouds_unknown.render_clouds, "true");

    assert_eq!(
        parse_options("chatVisibility:0\n", true).chat_visibility,
        "full"
    );
    assert_eq!(
        parse_options("chatVisibility:1\n", true).chat_visibility,
        "system"
    );
    assert_eq!(
        parse_options("chatVisibility:2\n", true).chat_visibility,
        "hidden"
    );
    assert_eq!(
        parse_options("chatVisibility:9\n", true).chat_visibility,
        "full"
    );
    assert_eq!(
        parse_options("chatVisibility:hidden\n", true).chat_visibility,
        "hidden"
    );
}

#[test]
fn parse_survives_corrupt_values() {
    let content = "fov:broken\ngamma:NaN\nrenderDistance:-5\nresourcePacks:not-json\n";
    let options = parse_options(content, true);

    assert_eq!(options.fov, 70.0);
    assert_eq!(options.gamma, 0.5);
    assert_eq!(options.render_distance, 12);
    assert!(options.resource_packs.is_empty());
}

#[test]
fn merge_parse_roundtrip() {
    let options = super::GameOptions {
        fov: 80.0,
        gamma: 0.8,
        particles: 2,
        chat_colors: false,
        resource_packs: vec!["file/Pack.zip".to_string()],
        ..super::GameOptions::default()
    };
    let merged = merge_options(None, &options, true);
    let parsed = parse_options(&merged, true);

    assert_eq!(parsed.fov, 80.0);
    assert_eq!(parsed.gamma, 0.8);
    assert_eq!(parsed.particles, 2);
    assert!(!parsed.chat_colors);
    assert_eq!(parsed.resource_packs, vec!["file/Pack.zip".to_string()]);
}

#[test]
fn parse_options_version_accepts_integers_only() {
    assert_eq!(parse_options_version("version:3465\nfov:0.5\n"), Some(3465));
    assert_eq!(parse_options_version("fov:0.5\nversion:3465\n"), Some(3465));
    assert_eq!(parse_options_version("version:1.20.1\n"), None);
    assert_eq!(parse_options_version("version:\n"), None);
    assert_eq!(parse_options_version("fov:0.5\n"), None);
}

#[test]
fn apply_options_version_replaces_invalid_and_keeps_order() {
    assert_eq!(
        apply_options_version("version:1.16.5\nfov:0.5\nlang:ru_ru\n", 2586),
        "version:2586\nfov:0.5\nlang:ru_ru\n"
    );
    assert_eq!(
        apply_options_version("fov:0.5\nlang:ru_ru\n", 2586),
        "version:2586\nfov:0.5\nlang:ru_ru\n"
    );
}

#[test]
fn client_data_version_reads_world_version_from_client_jar() {
    let dir = TempDir::new("client_data_version");
    write_test_zip(
        &dir.0.join("1.16.5.jar"),
        &[("version.json", br#"{"id":"1.16.5","world_version":2586}"#)],
    );

    assert_eq!(client_data_version(&dir.0, "1.16.5"), Some(2586));
}

#[test]
fn client_data_version_is_none_without_readable_jar() {
    let dir = TempDir::new("client_data_version_missing");
    write_test_zip(
        &dir.0.join("1.16.5.jar"),
        &[("net/minecraft/Client.class", b"\x00")],
    );

    assert_eq!(
        client_data_version(&dir.0, "1.16.5"),
        None,
        "jar без version.json не отдаёт data version"
    );
    assert_eq!(
        client_data_version(&dir.0, "1.20.1"),
        None,
        "отсутствующий jar не читаем"
    );
    assert_eq!(
        client_data_version(&dir.0, ""),
        None,
        "пустая версия не ищет файл"
    );
}

#[test]
fn client_data_version_is_none_for_broken_version_json() {
    let dir = TempDir::new("client_data_version_broken");
    write_test_zip(
        &dir.0.join("1.16.5.jar"),
        &[("version.json", b"{ not json")],
    );
    assert_eq!(client_data_version(&dir.0, "1.16.5"), None);

    write_test_zip(
        &dir.0.join("1.16.5.jar"),
        &[("version.json", br#"{"id":"1.16.5"}"#)],
    );
    assert_eq!(client_data_version(&dir.0, "1.16.5"), None);
}

#[test]
fn disable_narrator_replaces_lines_and_keeps_the_rest() {
    let patched = super::disable_narrator(
        "version:2586\nnarrator:2\nmouseSensitivity:0.5\nonboardAccessibility:true\n",
    );

    assert_eq!(
        patched,
        "version:2586\nnarrator:0\nmouseSensitivity:0.5\nonboardAccessibility:false\n"
    );
}

#[test]
fn disable_narrator_appends_missing_keys() {
    let patched = super::disable_narrator("version:2586\nfov:0.5\n");

    assert_eq!(
        patched,
        "version:2586\nfov:0.5\nnarrator:0\nonboardAccessibility:false\n"
    );
}
