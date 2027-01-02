use super::*;

#[test]
fn valid_version_accepts_release_charset_only() {
    for version in ["1.2.3", "1.0.0", "1.0.0-beta1", "2.0.0+build.5"] {
        assert!(
            valid_version(version),
            "версия {version:?} должна проходить чарсет-гейт"
        );
    }
    for version in [
        "",
        "..",
        ".",
        ".1",
        "1.",
        "1..2",
        "../evil",
        "a b",
        "1.2.3/evil",
        "версия",
        "%31",
    ] {
        assert!(
            !valid_version(version),
            "версия {version:?} должна отклоняться"
        );
    }
}

#[test]
fn update_endpoint_builds_auto_and_per_version_urls() {
    let auto = update_endpoint("https://mc.example.com", None).expect("auto-адрес");
    assert_eq!(
        auto.as_str(),
        "https://mc.example.com/v1/launcher/update/latest.json"
    );

    let per_version =
        update_endpoint("https://mc.example.com", Some("1.2.3")).expect("адрес версии");
    assert_eq!(
        per_version.as_str(),
        "https://mc.example.com/v1/launcher/update/1.2.3/latest.json"
    );
}

#[test]
fn update_endpoint_rejects_version_with_invalid_charset() {
    let error = update_endpoint("https://mc.example.com", Some("../evil"))
        .expect_err("обход пути в версии должен отклоняться");
    assert!(
        error.to_string().contains("Некорректная версия"),
        "ошибка должна называть причину: {error}"
    );
    assert!(update_endpoint("https://mc.example.com", Some("..")).is_err());
    assert!(update_endpoint("https://mc.example.com", Some("1..2")).is_err());
    assert!(update_endpoint("https://mc.example.com", Some("a b")).is_err());
    assert!(update_endpoint("https://mc.example.com", Some("")).is_err());
}
