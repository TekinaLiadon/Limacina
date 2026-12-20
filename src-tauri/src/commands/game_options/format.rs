use std::cmp::Ordering;
use std::io::Read;
use std::path::Path;

use crate::utils::compare_versions;
use zip::ZipArchive;

use super::{GameOptions, OPTIONS_VERSION_KEY};

const NARRATOR_DISABLED_VALUES: [(&str, &str); 2] =
    [("narrator", "0"), ("onboardAccessibility", "false")];
pub(super) const OPTIONS_RESOURCE_PACK_PREFIX: &str = "file/";
const CLIENT_VERSION_FILE: &str = "version.json";
const CLIENT_DATA_VERSION_KEY: &str = "world_version";

const FOV_MIN_DEG: f64 = 30.0;
const FOV_MAX_DEG: f64 = 110.0;
const FOV_OFFSET: f64 = 70.0;
const FOV_SCALE: f64 = 40.0;
const FOV_NORMALIZED_SINCE: &str = "1.19";

pub(super) fn format_bool(value: bool) -> String {
    if value { "true" } else { "false" }.to_string()
}

pub(super) fn parse_bool(raw: &str, fallback: bool) -> bool {
    match raw {
        "true" => true,
        "false" => false,
        _ => fallback,
    }
}

pub(super) fn parse_f64(raw: &str, fallback: f64) -> f64 {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
}

pub(super) fn parse_u32(raw: &str, fallback: u32) -> u32 {
    raw.trim().parse::<u32>().unwrap_or(fallback)
}

pub(super) fn uses_normalized_fov(mc_version: &str) -> bool {
    let version = mc_version.trim();
    version.is_empty() || compare_versions(version, FOV_NORMALIZED_SINCE) != Ordering::Less
}

pub(super) fn parse_fov(raw: Option<&str>, normalized: bool) -> f64 {
    let value = raw.and_then(|v| v.trim().parse::<f64>().ok().filter(|n| n.is_finite()));
    match value {
        Some(degrees) if normalized => {
            (degrees * FOV_SCALE + FOV_OFFSET).clamp(FOV_MIN_DEG, FOV_MAX_DEG)
        }
        Some(degrees) => degrees,
        None => FOV_OFFSET,
    }
}

pub(super) fn format_fov(degrees: f64, normalized: bool) -> f64 {
    if normalized {
        ((degrees - FOV_OFFSET) / FOV_SCALE).clamp(-1.0, 1.0)
    } else {
        degrees
    }
}

pub(super) fn normalize_clouds(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fast" => "fast".to_string(),
        "false" => "false".to_string(),
        _ => "true".to_string(),
    }
}

pub(super) fn parse_chat_visibility(raw: &str) -> String {
    match raw.trim() {
        "1" | "system" => "system".to_string(),
        "2" | "hidden" => "hidden".to_string(),
        _ => "full".to_string(),
    }
}

pub(super) fn format_chat_visibility(value: &str) -> String {
    match value {
        "system" => "1".to_string(),
        "hidden" => "2".to_string(),
        _ => "0".to_string(),
    }
}

pub(super) fn owned_values(
    options: &GameOptions,
    normalized_fov: bool,
) -> Vec<(&'static str, String)> {
    let mut packs = vec!["vanilla".to_string()];
    packs.extend(
        options
            .resource_packs
            .iter()
            .filter(|p| p.as_str() != "vanilla")
            .cloned(),
    );
    let resource_packs = serde_json::to_string(&packs).unwrap_or_else(|_| "[\"vanilla\"]".into());
    vec![
        ("fov", format_fov(options.fov, normalized_fov).to_string()),
        ("gamma", options.gamma.to_string()),
        ("renderDistance", options.render_distance.to_string()),
        (
            "simulationDistance",
            options.simulation_distance.to_string(),
        ),
        ("maxFps", options.max_fps.to_string()),
        ("enableVsync", format_bool(options.enable_vsync)),
        ("graphicsMode", options.graphics_mode.to_string()),
        ("mipmapLevels", options.mipmap_levels.to_string()),
        ("particles", options.particles.to_string()),
        ("entityShadows", format_bool(options.entity_shadows)),
        ("ao", format_bool(options.ao)),
        ("renderClouds", options.render_clouds.clone()),
        ("fullscreen", format_bool(options.fullscreen)),
        ("guiScale", options.gui_scale.to_string()),
        ("soundCategory_master", options.sound_master.to_string()),
        ("soundCategory_music", options.sound_music.to_string()),
        ("soundCategory_record", options.sound_record.to_string()),
        ("soundCategory_weather", options.sound_weather.to_string()),
        ("soundCategory_block", options.sound_block.to_string()),
        ("soundCategory_hostile", options.sound_hostile.to_string()),
        ("soundCategory_neutral", options.sound_neutral.to_string()),
        ("soundCategory_player", options.sound_player.to_string()),
        ("soundCategory_ambient", options.sound_ambient.to_string()),
        ("soundCategory_voice", options.sound_voice.to_string()),
        ("chatScale", options.chat_scale.to_string()),
        ("chatWidth", options.chat_width.to_string()),
        ("chatOpacity", options.chat_opacity.to_string()),
        ("chatLineSpacing", options.chat_line_spacing.to_string()),
        ("chatDelay", options.chat_delay.to_string()),
        (
            "textBackgroundOpacity",
            options.text_background_opacity.to_string(),
        ),
        (
            "chatVisibility",
            format_chat_visibility(&options.chat_visibility),
        ),
        ("chatColors", format_bool(options.chat_colors)),
        ("chatLinks", format_bool(options.chat_links)),
        ("chatLinksPrompt", format_bool(options.chat_links_prompt)),
        ("resourcePacks", resource_packs),
    ]
}

pub(super) fn apply_owned_values(
    lines: &mut Vec<(String, String)>,
    values: &[(&'static str, String)],
) {
    for (key, value) in values {
        if let Some(entry) = lines.iter_mut().find(|(k, _)| k == key) {
            entry.1 = value.clone();
        } else {
            lines.push(((*key).to_string(), value.clone()));
        }
    }
}

pub(super) fn serialize_lines(lines: &[(String, String)]) -> String {
    let mut out = String::new();
    for (key, value) in lines {
        out.push_str(key);
        out.push(':');
        out.push_str(value);
        out.push('\n');
    }
    out
}

pub(super) fn parse_lines(content: &str) -> Vec<(String, String)> {
    content
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            Some((key.trim().to_string(), value.to_string()))
        })
        .collect()
}

pub(super) fn owned_map(lines: &[(String, String)]) -> std::collections::HashMap<&str, &str> {
    lines
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect()
}

pub fn parse_options(content: &str, normalized_fov: bool) -> GameOptions {
    let defaults = GameOptions::default();
    let lines = parse_lines(content);
    let map = owned_map(&lines);

    let get = |key: &str| -> Option<&str> { map.get(key).copied() };

    let mut options = GameOptions {
        fov: parse_fov(get("fov"), normalized_fov),
        gamma: get("gamma").map_or(defaults.gamma, |v| parse_f64(v, defaults.gamma)),
        render_distance: get("renderDistance").map_or(defaults.render_distance, |v| {
            parse_u32(v, defaults.render_distance)
        }),
        simulation_distance: get("simulationDistance").map_or(defaults.simulation_distance, |v| {
            parse_u32(v, defaults.simulation_distance)
        }),
        max_fps: get("maxFps").map_or(defaults.max_fps, |v| parse_u32(v, defaults.max_fps)),
        enable_vsync: get("enableVsync").map_or(defaults.enable_vsync, |v| {
            parse_bool(v, defaults.enable_vsync)
        }),
        graphics_mode: get("graphicsMode").map_or(defaults.graphics_mode, |v| {
            parse_u32(v, defaults.graphics_mode)
        }),
        mipmap_levels: get("mipmapLevels").map_or(defaults.mipmap_levels, |v| {
            parse_u32(v, defaults.mipmap_levels)
        }),
        particles: get("particles")
            .map_or(defaults.particles, |v| parse_u32(v, defaults.particles)),
        entity_shadows: get("entityShadows").map_or(defaults.entity_shadows, |v| {
            parse_bool(v, defaults.entity_shadows)
        }),
        ao: get("ao").map_or(defaults.ao, |v| parse_bool(v, defaults.ao)),
        render_clouds: get("renderClouds").map_or(defaults.render_clouds.clone(), normalize_clouds),
        fullscreen: get("fullscreen")
            .map_or(defaults.fullscreen, |v| parse_bool(v, defaults.fullscreen)),
        gui_scale: get("guiScale").map_or(defaults.gui_scale, |v| parse_u32(v, defaults.gui_scale)),
        sound_master: get("soundCategory_master").map_or(defaults.sound_master, |v| {
            parse_f64(v, defaults.sound_master)
        }),
        sound_music: get("soundCategory_music")
            .map_or(defaults.sound_music, |v| parse_f64(v, defaults.sound_music)),
        sound_record: get("soundCategory_record").map_or(defaults.sound_record, |v| {
            parse_f64(v, defaults.sound_record)
        }),
        sound_weather: get("soundCategory_weather").map_or(defaults.sound_weather, |v| {
            parse_f64(v, defaults.sound_weather)
        }),
        sound_block: get("soundCategory_block")
            .map_or(defaults.sound_block, |v| parse_f64(v, defaults.sound_block)),
        sound_hostile: get("soundCategory_hostile").map_or(defaults.sound_hostile, |v| {
            parse_f64(v, defaults.sound_hostile)
        }),
        sound_neutral: get("soundCategory_neutral").map_or(defaults.sound_neutral, |v| {
            parse_f64(v, defaults.sound_neutral)
        }),
        sound_player: get("soundCategory_player").map_or(defaults.sound_player, |v| {
            parse_f64(v, defaults.sound_player)
        }),
        sound_ambient: get("soundCategory_ambient").map_or(defaults.sound_ambient, |v| {
            parse_f64(v, defaults.sound_ambient)
        }),
        sound_voice: get("soundCategory_voice")
            .map_or(defaults.sound_voice, |v| parse_f64(v, defaults.sound_voice)),
        chat_scale: get("chatScale")
            .map_or(defaults.chat_scale, |v| parse_f64(v, defaults.chat_scale)),
        chat_width: get("chatWidth")
            .map_or(defaults.chat_width, |v| parse_f64(v, defaults.chat_width)),
        chat_opacity: get("chatOpacity").map_or(defaults.chat_opacity, |v| {
            parse_f64(v, defaults.chat_opacity)
        }),
        chat_line_spacing: get("chatLineSpacing").map_or(defaults.chat_line_spacing, |v| {
            parse_f64(v, defaults.chat_line_spacing)
        }),
        chat_delay: get("chatDelay")
            .map_or(defaults.chat_delay, |v| parse_f64(v, defaults.chat_delay)),
        text_background_opacity: get("textBackgroundOpacity")
            .map_or(defaults.text_background_opacity, |v| {
                parse_f64(v, defaults.text_background_opacity)
            }),
        chat_visibility: get("chatVisibility")
            .map_or(defaults.chat_visibility.clone(), parse_chat_visibility),
        chat_colors: get("chatColors").map_or(defaults.chat_colors, |v| {
            parse_bool(v, defaults.chat_colors)
        }),
        chat_links: get("chatLinks")
            .map_or(defaults.chat_links, |v| parse_bool(v, defaults.chat_links)),
        chat_links_prompt: get("chatLinksPrompt").map_or(defaults.chat_links_prompt, |v| {
            parse_bool(v, defaults.chat_links_prompt)
        }),
        resource_packs: get("resourcePacks").map_or(defaults.resource_packs.clone(), |v| {
            serde_json::from_str::<Vec<String>>(v).unwrap_or(defaults.resource_packs.clone())
        }),
    };

    options.resource_packs.retain(|p| p != "vanilla");
    options
}

pub fn merge_options(content: Option<&str>, options: &GameOptions, normalized_fov: bool) -> String {
    let mut lines = content.map(parse_lines).unwrap_or_default();
    let values = owned_values(options, normalized_fov);

    apply_owned_values(&mut lines, &values);
    serialize_lines(&lines)
}

pub fn parse_options_version(content: &str) -> Option<u32> {
    parse_lines(content)
        .into_iter()
        .find(|(key, _)| key == OPTIONS_VERSION_KEY)
        .and_then(|(_, value)| value.trim().parse::<u32>().ok())
}

pub fn apply_options_version(content: &str, data_version: u32) -> String {
    let mut lines = parse_lines(content);
    match lines.iter_mut().find(|(key, _)| key == OPTIONS_VERSION_KEY) {
        Some(entry) => entry.1 = data_version.to_string(),
        None => lines.insert(
            0,
            (OPTIONS_VERSION_KEY.to_string(), data_version.to_string()),
        ),
    }
    serialize_lines(&lines)
}

pub(super) fn is_option_key(line: &str, key: &str) -> bool {
    line.trim_start()
        .strip_prefix(key)
        .is_some_and(|rest| rest.starts_with(':'))
}

pub fn disable_narrator(content: &str) -> String {
    let mut applied = [false; NARRATOR_DISABLED_VALUES.len()];
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            let matched = NARRATOR_DISABLED_VALUES
                .iter()
                .enumerate()
                .find(|(_, (key, _))| is_option_key(line, key));
            match matched {
                Some((index, (key, value))) => {
                    applied[index] = true;
                    format!("{key}:{value}")
                }
                None => line.to_string(),
            }
        })
        .collect();
    for (index, (key, value)) in NARRATOR_DISABLED_VALUES.iter().enumerate() {
        if !applied[index] {
            lines.push(format!("{key}:{value}"));
        }
    }

    let mut patched = lines.join("\n");
    patched.push('\n');
    patched
}

pub fn client_data_version(game_dir: &Path, mc_version: &str) -> Option<u32> {
    if mc_version.trim().is_empty() {
        return None;
    }
    let jar_path = game_dir.join(format!("{mc_version}.jar"));
    let file = std::fs::File::open(&jar_path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut entry = archive.by_name(CLIENT_VERSION_FILE).ok()?;
    let mut raw = String::new();
    entry.read_to_string(&mut raw).ok()?;
    let parsed: serde_json::Value = serde_json::from_str(&raw).ok()?;
    u32::try_from(parsed.get(CLIENT_DATA_VERSION_KEY)?.as_u64()?).ok()
}

#[cfg(test)]
mod tests {
    use super::{
        apply_options_version, client_data_version, merge_options, parse_options,
        parse_options_version,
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
}
