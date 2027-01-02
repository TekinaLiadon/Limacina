use super::{library_rel_path, maven_to_path, maven_to_url, resolve_library_rel_path};
use crate::test_support::library_mod;
use crate::utils::errors::LauncherError;

#[test]
fn path_for_valid_coordinate() {
    let path = maven_to_path("net.fabricmc:fabric-loader:0.16.9").expect("валидная координата");
    assert_eq!(
        path,
        std::path::PathBuf::from("net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar")
    );
}

#[test]
fn url_for_valid_coordinate() {
    let url = maven_to_url(
        "net.fabricmc:fabric-loader:0.16.9",
        "https://maven.fabricmc.net",
    )
    .expect("валидная координата");
    assert_eq!(
        url,
        "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
    );
}

#[test]
fn path_supports_classifier() {
    let path = maven_to_path("net.minecraftforge:mergetool:1.1.5:api")
        .expect("валидная координата с классификатором");
    assert_eq!(
        path,
        std::path::PathBuf::from("net/minecraftforge/mergetool/1.1.5/mergetool-1.1.5-api.jar")
    );
}

#[test]
fn path_supports_classifier_and_extension_suffix() {
    let path = maven_to_path("net.neoforged:mergetool:2.0.3:api@jar")
        .expect("валидная координата с классификатором и @jar");
    assert_eq!(
        path,
        std::path::PathBuf::from("net/neoforged/mergetool/2.0.3/mergetool-2.0.3-api.jar")
    );
}

#[test]
fn path_supports_extension_suffix_without_classifier() {
    let path = maven_to_path("org.ow2.asm:asm-util:9.7@jar").expect("валидная координата с @jar");
    assert_eq!(
        path,
        std::path::PathBuf::from("org/ow2/asm/asm-util/9.7/asm-util-9.7.jar")
    );
}

#[test]
fn url_supports_classifier() {
    let url = maven_to_url(
        "net.minecraftforge:mergetool:1.1.5:api",
        "https://maven.minecraftforge.net",
    )
    .expect("валидная координата с классификатором");
    assert_eq!(
            url,
            "https://maven.minecraftforge.net/net/minecraftforge/mergetool/1.1.5/mergetool-1.1.5-api.jar"
        );
}

#[test]
fn path_rejects_malformed_coordinates() {
    assert!(maven_to_path("fabric-loader").is_err());
    assert!(maven_to_path("net.fabricmc:fabric-loader").is_err());
    assert!(maven_to_path("net.fabricmc:fabric-loader:0.16.9:extra:more").is_err());
    assert!(maven_to_path("").is_err());
    assert!(maven_to_path(":fabric-loader:0.16.9").is_err());
    assert!(maven_to_path("net.fabricmc::0.16.9").is_err());
    assert!(maven_to_path("net.fabricmc:fabric-loader:").is_err());
    assert!(maven_to_path("net.fabricmc:fabric-loader:0.16.9:").is_err());
    assert!(maven_to_path("net.fabricmc:fabric-loader:0.16.9@").is_err());
}

#[test]
fn url_rejects_malformed_coordinates() {
    assert!(maven_to_url("fabric-loader", "https://maven.fabricmc.net").is_err());
    assert!(maven_to_url("net.fabricmc:fabric-loader", "https://maven.fabricmc.net").is_err());
    assert!(maven_to_url(":fabric-loader:0.16.9", "https://maven.fabricmc.net").is_err());
    assert!(maven_to_url("net.fabricmc::0.16.9", "https://maven.fabricmc.net").is_err());
    assert!(maven_to_url("net.fabricmc:fabric-loader:", "https://maven.fabricmc.net").is_err());
}

#[test]
fn path_accepts_live_loader_coordinates() {
    for name in [
        "net.minecraftforge:forge:1.20.1-47.3.0:universal",
        "cpw.mods:securejarhandler:2.1.10",
        "net.neoforged.fancymodloader:loader:2.0.4",
        "net.fabricmc:intermediary:1.20.1",
        "net.fabricmc:fabric-loader:0.16.9",
        "org.ow2.asm:asm:9.7",
    ] {
        assert!(
            maven_to_path(name).is_ok(),
            "живая координата из манифеста не должна отклоняться: {name}"
        );
    }
}

#[test]
fn path_rejects_unsafe_coordinates() {
    for name in [
        "..:evil:1.0",
        "../..:evil:1.0",
        "/etc:passwd:1.0",
        "C::evil:1.0",
        "..\\..:evil:1.0",
        "net.fabricmc:..:1.0",
        "net.fabricmc:fabric-loader:..",
        "net.fabricmc:fabric-loader:0.16.9@../../evil.jar",
    ] {
        assert!(
            maven_to_path(name).is_err(),
            "небезопасная координата должна отклоняться: {name}"
        );
    }
}

#[test]
fn url_rejects_unsafe_coordinates() {
    assert!(maven_to_url("..:evil:1.0", "https://maven.fabricmc.net").is_err());
    assert!(maven_to_url("/etc:passwd:1.0", "https://maven.fabricmc.net").is_err());
    assert!(maven_to_url("C::evil:1.0", "https://maven.fabricmc.net").is_err());
}

#[test]
fn library_rel_path_rejects_unsafe_name_derived_path() {
    let lib = library_mod("../..:evil:1.0", "");

    let error = library_rel_path(&lib).expect_err("враждебная координата должна отклоняться");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::LoaderSetup(_))
        ),
        "ошибка должна быть LoaderSetup: {error}"
    );
}

#[test]
fn library_rel_path_prefers_manifest_path() {
    let lib = library_mod(
        "org.ow2.asm:asm-util:9.7@jar",
        "org/ow2/asm/asm-util/9.7/asm-util-9.7.jar",
    );

    let path = library_rel_path(&lib).expect("путь библиотеки");

    assert_eq!(
        path,
        std::path::PathBuf::from("org/ow2/asm/asm-util/9.7/asm-util-9.7.jar")
    );
}

#[test]
fn library_rel_path_falls_back_to_name() {
    let lib = library_mod("net.minecraftforge:mergetool:1.1.5:api", "");

    let path = library_rel_path(&lib).expect("путь библиотеки");

    assert_eq!(
        path,
        std::path::PathBuf::from("net/minecraftforge/mergetool/1.1.5/mergetool-1.1.5-api.jar")
    );
}

#[test]
fn library_rel_path_rejects_unsafe_manifest_path() {
    let lib = library_mod("net.fabricmc:fabric-loader:0.16.9", "../escape.jar");

    assert!(
        library_rel_path(&lib).is_err(),
        "путь с выходом за пределы каталога должен отклоняться"
    );
}

#[test]
fn library_rel_path_errors_when_name_unparseable_and_path_empty() {
    let lib = library_mod("fabric-loader", "");

    assert!(library_rel_path(&lib).is_err());
}

#[test]
fn maven_path_and_url_share_relative_layout() {
    let coord = "net.neoforged:mergetool:2.0.3:api@jar";

    let path = maven_to_path(coord).expect("путь координаты");
    let url = maven_to_url(coord, "https://maven.neoforged.net/releases").expect("url координаты");

    assert_eq!(
        url,
        format!(
            "https://maven.neoforged.net/releases/{}",
            path.to_string_lossy()
        )
    );
}

#[test]
fn maven_parse_errors_wrap_the_coordinate_for_path_and_url() {
    for coord in ["fabric-loader", "net.fabricmc:fabric-loader:0.16.9@"] {
        let path_error = maven_to_path(coord).expect_err("некорректная координата");
        let url_error =
            maven_to_url(coord, "https://maven.fabricmc.net").expect_err("некорректная координата");

        for error in [path_error, url_error] {
            let text = error.to_string();
            assert!(
                text.contains("Не удалось разобрать Maven-координату"),
                "{text}"
            );
            assert!(text.contains("Некорректная Maven-координата"), "{text}");
        }
    }
}

#[test]
fn resolve_library_rel_path_prefers_path_and_falls_back_to_maven_name() {
    assert_eq!(
        resolve_library_rel_path(
            "net.fabricmc:fabric-loader:0.16.9",
            "custom/lib.jar",
            "пути библиотеки"
        )
        .expect("путь из манифеста"),
        std::path::PathBuf::from("custom/lib.jar")
    );
    assert_eq!(
        resolve_library_rel_path("net.fabricmc:fabric-loader:0.16.9", "", "пути библиотеки")
            .expect("путь из координаты"),
        std::path::PathBuf::from("net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar")
    );
    let error = resolve_library_rel_path(
        "net.fabricmc:fabric-loader:0.16.9",
        "../escape.jar",
        "пути библиотеки",
    )
    .expect_err("обход каталога должен отклоняться");
    assert!(
        error
            .to_string()
            .contains("Некорректное значение пути библиотеки: ../escape.jar"),
        "{error}"
    );
    assert!(resolve_library_rel_path("bad", "", "пути библиотеки").is_err());
}
