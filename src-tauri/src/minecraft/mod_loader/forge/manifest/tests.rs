use super::group_forge_versions;
use crate::test_support::loader_metadata;

#[test]
fn group_forge_versions_groups_by_mc_and_skips_unsuffixed() {
    let index = group_forge_versions(loader_metadata(&[
        "1.20.1-47.2.0",
        "1.20.1-47.1.3",
        "1.19.4-45.0.0",
        "bogus",
    ]));

    assert_eq!(
        index.get("1.20.1").map(Vec::as_slice),
        Some(&["47.2.0".to_string(), "47.1.3".to_string()][..])
    );
    assert_eq!(
        index.get("1.19.4").map(Vec::as_slice),
        Some(&["45.0.0".to_string()][..])
    );
    assert_eq!(index.len(), 2, "версия без суффикса mc пропускается");
}
