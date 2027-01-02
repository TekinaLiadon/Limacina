use super::transform_fabric_manifest;
use crate::minecraft::mod_loader::fabric::structs::FabricManifest;
use crate::test_support::fabric_manifest_json;
use serde_json::json;

fn fabric_libraries() -> serde_json::Value {
    json!([
        {"name": "org.ow2.asm:asm:9.6", "url": null, "sha1": "hash-asm", "size": 120},
        {"name": "net.fabricmc:tiny-remapper:0.8.2", "url": null, "md5": "x"}
    ])
}

#[test]
fn transform_builds_versions_with_loader_intermediary_and_common_libraries() {
    let manifest: FabricManifest = serde_json::from_value(fabric_manifest_json(
        json!("net.fabricmc.loader.impl.launch.knot.KnotClient"),
        fabric_libraries(),
    ))
    .expect("парсинг манифеста Fabric");

    let versions = transform_fabric_manifest(vec![manifest]).expect("трансформация");

    assert_eq!(versions.len(), 1);
    let version = &versions[0];
    assert_eq!(version.id, "0.16.9");
    assert_eq!(
        version.main_class,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
    );
    assert_eq!(
        version.url,
        "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
    );

    assert_eq!(version.library.len(), 3);
    assert_eq!(
        version.library[0].url,
        "https://maven.fabricmc.net/org/ow2/asm/asm/9.6/asm-9.6.jar"
    );
    assert_eq!(version.library[0].hash, "hash-asm");
    assert_eq!(version.library[0].size, 120);
    assert_eq!(
        version.library[1].hash, "",
        "библиотека без sha1 получает пустой хеш"
    );
    assert_eq!(
        version.library[1].size, 1,
        "библиотека без размера получает единицу"
    );
    assert_eq!(
        version.library[2].name, "net.fabricmc:intermediary:1.20.1",
        "intermediary добавляется последней библиотекой"
    );
}

#[test]
fn transform_reads_client_main_class_from_object_form() {
    let manifest: FabricManifest = serde_json::from_value(fabric_manifest_json(
        json!({
            "client": "cpw.mods.ClientMain",
            "server": "cpw.mods.ServerMain"
        }),
        fabric_libraries(),
    ))
    .expect("парсинг манифеста Fabric");

    let versions = transform_fabric_manifest(vec![manifest]).expect("трансформация");

    assert_eq!(
        versions[0].main_class, "cpw.mods.ClientMain",
        "объектная форма mainClass берёт client"
    );
}

#[test]
fn transform_uses_library_url_from_launcher_meta_with_fallback() {
    let mut value = fabric_manifest_json(
        json!("net.fabricmc.loader.impl.launch.knot.KnotClient"),
        fabric_libraries(),
    );
    value["launcherMeta"]["libraries"]["common"][0]["url"] =
        json!("https://maven.other.example/libraries/");
    value["launcherMeta"]["libraries"]["common"][1]["url"] = json!(null);
    let manifest: FabricManifest = serde_json::from_value(value).expect("парсинг");

    let versions = transform_fabric_manifest(vec![manifest]).expect("трансформация");

    assert_eq!(
        versions[0].library[0].url,
        "https://maven.other.example/libraries/org/ow2/asm/asm/9.6/asm-9.6.jar",
        "чужой хост из launcherMeta должен использоваться, иначе библиотека получит 404"
    );
    assert_eq!(
        versions[0].library[1].url,
        "https://maven.fabricmc.net/net/fabricmc/tiny-remapper/0.8.2/tiny-remapper-0.8.2.jar",
        "пустой url падает на константу maven.fabricmc.net"
    );
}

#[test]
fn transform_reports_malformed_coordinates() {
    let library_manifest: FabricManifest = serde_json::from_value(fabric_manifest_json(
        json!("net.fabricmc.loader.impl.launch.knot.KnotClient"),
        json!([{"name": "fabric-loader", "url": null}]),
    ))
    .expect("парсинг манифеста Fabric");

    let error = transform_fabric_manifest(vec![library_manifest])
        .expect_err("некорректная координата библиотеки");
    let text = error.to_string();
    assert!(
        text.contains("Не удалось определить URL библиотеки Fabric"),
        "ошибка должна называть стадию библиотеки: {text}"
    );
    assert!(text.contains("Некорректная Maven-координата"), "{text}");

    let mut value = fabric_manifest_json(
        json!("net.fabricmc.loader.impl.launch.knot.KnotClient"),
        fabric_libraries(),
    );
    value["intermediary"]["maven"] = json!("fabric-loader");
    let intermediary: FabricManifest =
        serde_json::from_value(value.clone()).expect("парсинг манифеста Fabric");
    let error = transform_fabric_manifest(vec![intermediary])
        .expect_err("некорректная координата intermediary");
    assert!(
        error
            .to_string()
            .contains("Не удалось определить URL intermediary"),
        "{error}"
    );

    value["intermediary"]["maven"] = json!("net.fabricmc:intermediary:1.20.1");
    value["loader"]["maven"] = json!("fabric-loader");
    let loader: FabricManifest = serde_json::from_value(value).expect("парсинг манифеста Fabric");
    let error =
        transform_fabric_manifest(vec![loader]).expect_err("некорректная координата загрузчика");
    assert!(
        error
            .to_string()
            .contains("Не удалось определить URL загрузчика Fabric"),
        "{error}"
    );
}

#[test]
fn library_mod_keeps_fields_and_clears_path() {
    let lib = super::library_mod(
        "org.ow2.asm:asm:9.6".to_string(),
        "https://maven.fabricmc.net/org/ow2/asm/asm/9.6/asm-9.6.jar".to_string(),
        "hash".to_string(),
        42,
    );

    assert_eq!(lib.name, "org.ow2.asm:asm:9.6");
    assert_eq!(lib.path, "");
    assert_eq!(
        lib.url,
        "https://maven.fabricmc.net/org/ow2/asm/asm/9.6/asm-9.6.jar"
    );
    assert_eq!(lib.hash, "hash");
    assert_eq!(lib.size, 42);
}
