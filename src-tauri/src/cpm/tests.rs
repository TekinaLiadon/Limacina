use super::*;
use crate::test_support::cpm_model_entry;

fn parsed_selected(merged: Result<Option<String>>) -> serde_json::Map<String, serde_json::Value> {
    serde_json::from_str(&merged.unwrap().unwrap()).unwrap()
}

fn two_entry_manifest() -> CpmModelManifest {
    CpmModelManifest {
        models: vec![
            cpm_model_entry(Some(1), "a.cpmmodel", false),
            cpm_model_entry(Some(2), "b.cpmmodel", false),
        ],
    }
}

#[test]
fn update_cpm_config_returns_none_when_unchanged() {
    let result = update_cpm_config(Some(r#"{"keybinds": {}}"#), |_| false).unwrap();
    assert!(result.is_none());
}

#[test]
fn update_cpm_config_serializes_pretty_after_change() {
    let result = update_cpm_config(None, |root| {
        root.insert(
            "selectedModel".to_string(),
            serde_json::Value::String("a.cpmmodel".to_string()),
        );
        true
    })
    .unwrap()
    .unwrap();
    assert_eq!(result, "{\n  \"selectedModel\": \"a.cpmmodel\"\n}");
}

#[test]
fn update_cpm_config_recovers_corrupt_content_as_empty_map() {
    let result = update_cpm_config(Some("{ not json"), |root| root.is_empty())
        .unwrap()
        .unwrap();
    assert_eq!(result, "{}");
}

#[test]
fn merge_creates_config_with_selection_when_missing() {
    let root = parsed_selected(merge_selected_model(None, "limacina_local_test.cpmmodel"));
    assert_eq!(root["selectedModel"], "limacina_local_test.cpmmodel");
}

#[test]
fn merge_preserves_existing_keys() {
    let existing = r#"{"keybinds": {"glide": "KEY_G"}, "selectedModel": "old.cpmmodel"}"#;
    let root = parsed_selected(merge_selected_model(Some(existing), "new.cpmmodel"));
    assert_eq!(root["selectedModel"], "new.cpmmodel");
    assert_eq!(root["keybinds"]["glide"], "KEY_G");
}

#[test]
fn merge_skips_write_when_selection_unchanged() {
    let existing = r#"{"selectedModel": "same.cpmmodel"}"#;
    assert!(merge_selected_model(Some(existing), "same.cpmmodel")
        .unwrap()
        .is_none());
}

#[test]
fn merge_recovers_from_corrupt_config() {
    let root = parsed_selected(merge_selected_model(Some("{ not json"), "new.cpmmodel"));
    assert_eq!(root["selectedModel"], "new.cpmmodel");
}

#[test]
fn remove_selected_model_keeps_other_keys() {
    let existing = r#"{"keybinds": {"glide": "KEY_G"}, "selectedModel": "old.cpmmodel"}"#;
    let root = parsed_selected(remove_selected_model(Some(existing)));
    assert!(root.get("selectedModel").is_none());
    assert!(root.get("keybinds").is_some());
}

#[test]
fn remove_selected_model_is_noop_without_key_or_content() {
    assert!(remove_selected_model(Some(r#"{"keybinds": {}}"#))
        .unwrap()
        .is_none());
    assert!(remove_selected_model(None).unwrap().is_none());
    assert!(remove_selected_model(Some("{ not json")).unwrap().is_none());
}

#[test]
fn manifest_tolerates_legacy_limit_field() {
    let manifest: CpmModelManifest = serde_json::from_str("{}").unwrap();
    assert!(manifest.models.is_empty());
    let manifest: CpmModelManifest = serde_json::from_str(r#"{"limit": 3}"#).unwrap();
    assert!(manifest.models.is_empty());
}

fn legacy_entry(format: Option<&str>) -> String {
    let format = match format {
        Some(format) => format!(r#","format":"{format}""#),
        None => String::new(),
    };
    format!(
        r#"{{"id":1,"file":"hero.cpmmodel","name":"Hero","url":null,"skin_type":null,"offline":true{format}}}"#
    )
}

#[test]
fn entry_without_format_field_reads_as_cpm() {
    let entry: CpmModelEntry = serde_json::from_str(&legacy_entry(None)).unwrap();
    assert_eq!(entry.format, None);
    assert_eq!(entry.format.unwrap_or_default(), ModelFormat::Cpm);
}

#[test]
fn entry_with_unknown_format_reads_as_cpm() {
    let entry: CpmModelEntry = serde_json::from_str(&legacy_entry(Some("sketchfab"))).unwrap();
    assert_eq!(entry.format, Some(ModelFormat::Cpm));
    let entry: CpmModelEntry = serde_json::from_str(&legacy_entry(Some("CPM"))).unwrap();
    assert_eq!(entry.format, Some(ModelFormat::Cpm));
}

#[test]
fn entry_with_non_string_format_reads_as_cpm() {
    let json = r#"{"id":1,"file":"hero.cpmmodel","name":"Hero","url":null,"skin_type":null,"offline":true,"format":7}"#;
    let entry: CpmModelEntry = serde_json::from_str(json).unwrap();
    assert_eq!(entry.format, Some(ModelFormat::Cpm));
}

#[test]
fn entry_format_round_trip_preserves_fields() {
    let entry = CpmModelEntry {
        id: Some(4),
        file: "hero.cpmmodel".to_string(),
        name: "Hero".to_string(),
        url: None,
        skin_type: None,
        offline: true,
        format: Some(ModelFormat::Bbmodel),
    };

    let json = serde_json::to_string(&entry).unwrap();
    assert!(
        json.contains(r#""format":"bbmodel""#),
        "формат пишется lowercase-строкой: {json}"
    );

    let restored: CpmModelEntry = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.format, Some(ModelFormat::Bbmodel));
    assert_eq!(restored.name, "Hero");
    assert_eq!(restored.file, "hero.cpmmodel");
    assert!(restored.offline);
}

#[test]
fn entry_format_serializes_cpm_lowercase() {
    let entry: CpmModelEntry = serde_json::from_str(&legacy_entry(Some("cpm"))).unwrap();
    let json = serde_json::to_string(&entry).unwrap();
    assert!(
        json.contains(r#""format":"cpm""#),
        "явный cpm пишется строкой: {json}"
    );
}

#[test]
fn rebind_keeps_existing_valid_selection() {
    let manifest = two_entry_manifest();
    assert_eq!(
        rebind_selection(&manifest, Some("a.cpmmodel"), true, true),
        RebindDecision::Keep
    );
    assert_eq!(
        rebind_selection(&manifest, Some("a.cpmmodel"), true, false),
        RebindDecision::Keep
    );
}

#[test]
fn rebind_selects_newest_when_nothing_selected_and_models_added() {
    let manifest = two_entry_manifest();
    assert_eq!(
        rebind_selection(&manifest, None, false, true),
        RebindDecision::Select("b.cpmmodel".to_string())
    );
}

#[test]
fn rebind_ignores_offline_entries_when_reselecting() {
    let manifest = CpmModelManifest {
        models: vec![cpm_model_entry(None, "local.cpmmodel", true)],
    };
    assert_eq!(
        rebind_selection(&manifest, None, false, true),
        RebindDecision::Keep
    );
}

#[test]
fn rebind_does_not_depend_on_format() {
    let mut bbmodel = cpm_model_entry(Some(3), "blockbench.cpmmodel", false);
    bbmodel.format = Some(ModelFormat::Bbmodel);
    let mut cpm = cpm_model_entry(Some(4), "plain.cpmmodel", false);
    cpm.format = Some(ModelFormat::Cpm);
    let manifest = CpmModelManifest {
        models: vec![bbmodel, cpm],
    };

    assert_eq!(
        rebind_selection(&manifest, Some("blockbench.cpmmodel"), true, false),
        RebindDecision::Keep
    );
    assert_eq!(
        rebind_selection(&manifest, None, false, true),
        RebindDecision::Select("plain.cpmmodel".to_string())
    );
}

#[test]
fn rebind_selects_newest_when_selection_stale() {
    let manifest = two_entry_manifest();
    assert_eq!(
        rebind_selection(&manifest, Some("gone.cpmmodel"), false, false),
        RebindDecision::Select("b.cpmmodel".to_string())
    );
}

#[test]
fn rebind_clears_stale_selection_without_candidates() {
    let manifest = CpmModelManifest::default();
    assert_eq!(
        rebind_selection(&manifest, Some("gone.cpmmodel"), false, false),
        RebindDecision::Clear
    );
}

#[test]
fn model_file_name_sanitizes_model_name() {
    assert_eq!(model_file_name(7, "Hero"), "limacina_7_Hero.cpmmodel");
    assert_eq!(
        model_file_name(12, "Dark/Vader"),
        "limacina_12_Dark_Vader.cpmmodel"
    );
    assert_eq!(
        model_file_name(3, "///"),
        "limacina_3____.cpmmodel",
        "запрещённые символы заменяются на подчёркивания"
    );
    assert_eq!(
        model_file_name(4, "  "),
        "limacina_4_model.cpmmodel",
        "пустое после очистки имя заменяется на model"
    );
    assert_eq!(
        local_model_file_name("Hero"),
        "limacina_local_Hero.cpmmodel"
    );
}

#[test]
fn link_definition_encodes_stub_block() {
    let data = build_link_definition("https://example.com/m/1", SKIN_TYPE_SLIM).unwrap();
    assert_eq!(
        PART_DEFINITION_LINK, 4,
        "ModelPartType.DEFINITION_LINK ordinal"
    );
    assert_eq!(data[0], MODEL_HEADER);
    assert_eq!(&data[1..4], &[PART_SKIN_TYPE, 1, SKIN_TYPE_SLIM]);
    let link = b"raw:https://example.com/m/1";
    assert_eq!(data[4], PART_DEFINITION_LINK);
    assert_eq!(data[5] as usize, link.len() + 1);
    assert_eq!(data[6] as usize, link.len());
    assert_eq!(&data[7..7 + link.len()], link);
    assert_eq!(&data[7 + link.len()..7 + link.len() + 2], &[PART_END, 0]);
}

#[test]
fn link_definition_rejects_oversized_url() {
    let url = format!("https://example.com/{}", "a".repeat(300));
    assert!(build_link_definition(&url, SKIN_TYPE_DEFAULT).is_err());
}

#[test]
fn player_model_file_checksum_covers_body_without_header() {
    let container = build_player_model_file("Test", &[1, 2, 3]);
    assert_eq!(container[0], MODEL_HEADER);
    let body = &container[1..container.len() - 2];
    let mut sum: u32 = 0;
    for &b in body {
        sum = (sum + b as u32) & 0xFFFF;
    }
    assert_eq!(container[container.len() - 2], (sum >> 8) as u8);
    assert_eq!(container[container.len() - 1], (sum & 0xFF) as u8);
}
