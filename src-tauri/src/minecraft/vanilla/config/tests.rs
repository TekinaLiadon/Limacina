use super::*;

use super::get_classpath;
use crate::minecraft::structs::LaunchConfig;
use crate::minecraft::vanilla::structs::Library;
use crate::test_support::{
    gson_library, gson_library_no_url, jopt_simple_library, logging_library, test_launch_config,
    TempDir,
};
use crate::utils::env_info::{get_arch_label, get_current_os};
use std::fs;
use std::path::{Path, PathBuf};

fn natives_library_1_21(classifier: &str, os_name: &str) -> serde_json::Value {
    serde_json::json!({
        "name": format!("org.lwjgl:lwjgl:3.3.3:{classifier}"),
        "rules": [{ "action": "allow", "os": { "name": os_name } }],
        "downloads": {
            "artifact": {
                "path": format!("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-{classifier}.jar"),
                "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "size": 1,
                "url": format!(
                    "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-{classifier}.jar"
                )
            }
        }
    })
}

fn platform_natives_classifier() -> &'static str {
    match (get_current_os(), get_arch_label()) {
        ("windows", "x86") => "natives-windows-x86",
        ("windows", "aarch64") => "natives-windows-arm64",
        ("windows", _) => "natives-windows",
        ("osx", "aarch64") => "natives-macos-arm64",
        ("osx", _) => "natives-macos",
        ("linux", _) => "natives-linux",
        other => panic!("неожиданная платформа тестового хоста: {other:?}"),
    }
}

fn foreign_natives_classifiers() -> Vec<&'static str> {
    [
        "natives-windows",
        "natives-windows-x86",
        "natives-windows-arm64",
        "natives-macos",
        "natives-macos-arm64",
        "natives-linux",
        "natives-linux-arm64",
    ]
    .into_iter()
    .filter(|classifier| *classifier != platform_natives_classifier())
    .collect()
}

fn lwjgl_1_21_libraries() -> Vec<Library> {
    let current_os = get_current_os().to_string();
    let mut libs_json = vec![logging_library()];
    libs_json.push(natives_library_1_21(
        platform_natives_classifier(),
        &current_os,
    ));
    for classifier in foreign_natives_classifiers() {
        libs_json.push(natives_library_1_21(classifier, &current_os));
    }
    serde_json::from_value(serde_json::Value::Array(libs_json)).unwrap()
}

fn store_library_jar(libraries_dir: &Path, rel_path: &str) {
    let path = libraries_dir.join(rel_path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"jar").unwrap();
}

fn libs_with_one_missing_url() -> Vec<Library> {
    serde_json::from_value(serde_json::json!([
        logging_library(),
        gson_library_no_url()
    ]))
    .unwrap()
}

fn logging_jar_setup(tag: &str) -> (TempDir, PathBuf, LaunchConfig) {
    let dir = TempDir::new(tag);
    let root = dir.0.clone();
    let libraries_dir = root.join("libraries");
    let path = libraries_dir.join("com/mojang/logging/1.0.0/logging-1.0.0.jar");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"jar").unwrap();
    let config = test_launch_config(&root);
    (dir, libraries_dir, config)
}

#[tokio::test]
async fn get_classpath_includes_existing_libraries() {
    let libs: Vec<Library> = serde_json::from_value(serde_json::json!([
        logging_library(),
        jopt_simple_library(),
        gson_library(),
    ]))
    .unwrap();

    let dir = TempDir::new("classpath_ok");
    let root = dir.0.clone();
    let libraries_dir = root.join("libraries");
    let created = [
        "com/mojang/logging/1.0.0/logging-1.0.0.jar",
        "net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar",
        "com/google/code/gson/gson/2.8.9/gson-2.8.9.jar",
    ];
    for rel in created {
        let path = libraries_dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"jar").unwrap();
    }

    let config = test_launch_config(&root);

    let paths = get_classpath(&libs, &config).await.unwrap();

    assert_eq!(paths.len(), 3);
    for rel in created {
        let expected = libraries_dir.join(rel).to_string_lossy().into_owned();
        assert!(paths.contains(&expected), "{} нет в {:?}", expected, paths);
    }

    drop(dir);
    assert!(!root.exists(), "временная директория не удалена");
}

#[tokio::test]
async fn get_classpath_errors_for_missing_library() {
    let libs: Vec<Library> =
        serde_json::from_value(serde_json::json!([logging_library(), gson_library()])).unwrap();

    let (dir, _libraries_dir, config) = logging_jar_setup("classpath_missing");

    let error = get_classpath(&libs, &config)
        .await
        .expect_err("отсутствующая библиотека — ошибка");

    let message = error.to_string();
    assert!(
        message.contains("com/google/code/gson/gson/2.8.9/gson-2.8.9.jar"),
        "ошибка должна называть файл библиотеки: {message}"
    );
    assert!(
        message.contains("проверку целостности"),
        "ошибка должна подсказать проверку целостности: {message}"
    );

    drop(dir);
    assert!(!_libraries_dir.exists(), "временная директория не удалена");
}

#[tokio::test]
async fn get_classpath_allows_missing_library_without_download_url() {
    let libs = libs_with_one_missing_url();

    let (dir, libraries_dir, config) = logging_jar_setup("classpath_no_url");

    let paths = get_classpath(&libs, &config)
        .await
        .expect("библиотека без url не требует файла");

    assert_eq!(paths.len(), 1);
    assert!(
        !paths.iter().any(|p| p.contains("gson")),
        "отсутствующая библиотека без url не должна попадать в classpath: {:?}",
        paths
    );

    drop(dir);
    assert!(!libraries_dir.exists(), "временная директория не удалена");
}

#[tokio::test]
async fn get_classpath_rejects_traversal_artifact_path() {
    let libs: Vec<Library> = serde_json::from_value(serde_json::json!([
        logging_library(),
        {
            "name": "evil:payload:1.0",
            "downloads": {
                "artifact": {
                    "path": "../../evil.jar",
                    "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "size": 1,
                    "url": "https://libraries.minecraft.net/evil/evil.jar"
                }
            }
        }
    ]))
    .unwrap();

    let dir = TempDir::new("classpath_traversal");
    let config = test_launch_config(&dir.0);

    let error = get_classpath(&libs, &config)
        .await
        .expect_err("путь с обходом каталогов должен отклоняться");

    let message = error.to_string();
    assert!(
        message.contains("Некорректное значение пути библиотеки в манифесте"),
        "ошибка должна называть небезопасный путь: {message}"
    );
    assert!(
        message.contains("../../evil.jar"),
        "ошибка должна показывать сам путь: {message}"
    );

    drop(dir);
}

#[tokio::test]
async fn get_classpath_skips_foreign_platform_natives_jars() {
    let libs = lwjgl_1_21_libraries();
    let matching = platform_natives_classifier();

    let dir = TempDir::new("classpath_platform_natives");
    let root = dir.0.clone();
    let libraries_dir = root.join("libraries");
    store_library_jar(&libraries_dir, "com/mojang/logging/1.0.0/logging-1.0.0.jar");
    store_library_jar(
        &libraries_dir,
        &format!("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-{matching}.jar"),
    );
    let config = test_launch_config(&root);

    let paths = get_classpath(&libs, &config)
        .await
        .unwrap_or_else(|error| panic!("чужие natives-варианты не должны требоваться: {error}"));

    let natives_paths: Vec<&String> = paths
        .iter()
        .filter(|p| p.contains("lwjgl-3.3.3-natives-"))
        .collect();
    assert_eq!(
        natives_paths.len(),
        1,
        "в classpath должен попасть только natives текущей платформы: {paths:?}"
    );
    assert!(
        natives_paths[0].contains(&format!("lwjgl-3.3.3-{matching}.jar")),
        "выбран неверный natives-вариант: {natives_paths:?}, ожидался {matching}"
    );

    drop(dir);
    assert!(!root.exists(), "временная директория не удалена");
}

#[tokio::test]
async fn get_classpath_still_requires_current_platform_natives() {
    let libs = lwjgl_1_21_libraries();
    let matching = platform_natives_classifier();

    let (dir, _libraries_dir, config) = logging_jar_setup("classpath_natives_missing");

    let error = get_classpath(&libs, &config)
        .await
        .expect_err("отсутствующий natives текущей платформы — ошибка");

    let message = error.to_string();
    assert!(
        message.contains(&format!("lwjgl-3.3.3-{matching}.jar")),
        "ошибка должна называть natives текущей платформы: {message}"
    );
    for classifier in foreign_natives_classifiers() {
        assert!(
            !message.contains(classifier),
            "чужой natives-вариант {classifier} не должен требоваться: {message}"
        );
    }

    drop(dir);
    assert!(!_libraries_dir.exists(), "временная директория не удалена");
}

#[tokio::test]
async fn get_classpath_rejects_traversal_in_artifact_path() {
    let libs: Vec<Library> = serde_json::from_value(serde_json::json!([{
        "name": "com.example:evil:1.0",
        "downloads": {
            "artifact": {
                "path": "../../evil.jar",
                "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "size": 1,
                "url": "https://example.test/evil.jar"
            }
        }
    }]))
    .unwrap();

    let dir = TempDir::new("classpath_traversal");
    let root = dir.0.clone();
    let libraries_dir = root.join("libraries");
    fs::create_dir_all(&libraries_dir).unwrap();
    let config = test_launch_config(&root);

    let error = get_classpath(&libs, &config)
        .await
        .expect_err("traversal в artifact.path должен быть отклонён");

    let message = error.to_string();
    assert!(
        message.contains("пути библиотеки в манифесте"),
        "ошибка должна называть контекст: {message}"
    );
    assert!(
        message.contains("../"),
        "ошибка должна содержать traversal-путь: {message}"
    );

    drop(dir);
    assert!(!root.exists(), "временная директория не удалена");
}

mod filter_classpath_tests {
    use super::filter_classpath;

    const WIN_SEP: bool = cfg!(windows);

    fn maven_path(group: &str, artifact: &str, version: &str) -> String {
        let sep = if WIN_SEP { "\\" } else { "/" };
        let group_path = group.replace('.', sep);
        format!(
            "{p}libraries{p}{g}{p}{a}{p}{v}{p}{a}-{v}.jar",
            p = sep,
            g = group_path,
            a = artifact,
            v = version
        )
    }

    fn to_os(input: &str) -> String {
        if WIN_SEP {
            input.replace('/', "\\")
        } else {
            input.to_string()
        }
    }

    #[test]
    fn keeps_latest_version_of_same_artifact() {
        let classpath = vec![
            maven_path("org.ow2.asm", "asm", "9.1"),
            maven_path("org.ow2.asm", "asm", "9.7"),
        ];
        let result = filter_classpath(classpath);
        assert_eq!(result, vec![maven_path("org.ow2.asm", "asm", "9.7")]);
    }

    #[test]
    fn keeps_both_artifacts_with_same_id_in_different_groups() {
        let classpath = vec![
            maven_path("com.example.one", "library", "1.0"),
            maven_path("com.example.two", "library", "2.0"),
        ];
        let result = filter_classpath(classpath);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn keeps_non_maven_entries_as_is() {
        let jar = to_os("game/1.20.1.jar");
        let classpath = vec![jar.clone(), jar.clone()];
        let result = filter_classpath(classpath);
        assert_eq!(result, vec![jar]);
    }

    #[test]
    fn deduplicates_identical_paths() {
        let classpath = vec![
            maven_path("org.lwjgl", "lwjgl", "3.3.1"),
            maven_path("org.lwjgl", "lwjgl", "3.3.1"),
        ];
        let result = filter_classpath(classpath);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn preserves_input_order_of_kept_entries() {
        let classpath = vec![
            maven_path("net.fabricmc", "fabric-loader", "0.16.9"),
            maven_path("org.ow2.asm", "asm", "9.1"),
            maven_path("org.ow2.asm", "asm", "9.7"),
        ];
        let result = filter_classpath(classpath);
        assert_eq!(
            result,
            vec![
                maven_path("net.fabricmc", "fabric-loader", "0.16.9"),
                maven_path("org.ow2.asm", "asm", "9.7"),
            ]
        );
    }

    #[test]
    fn version_jar_with_dashed_version_still_recognized() {
        let path = to_os(
            "project/libraries/net/neoforged/neoforge/20.4.80-beta/neoforge-20.4.80-beta.jar",
        );
        let result = filter_classpath(vec![path.clone()]);
        assert_eq!(result, vec![path]);
    }

    #[test]
    fn keeps_base_and_natives_classifier_of_same_version() {
        let natives = format!(
            "{p}libraries{p}org{p}lwjgl{p}lwjgl{p}3.3.3{p}lwjgl-3.3.3-natives-linux.jar",
            p = if WIN_SEP { "\\" } else { "/" }
        );
        let result = filter_classpath(vec![
            maven_path("org.lwjgl", "lwjgl", "3.3.3"),
            natives.clone(),
        ]);
        assert_eq!(
            result,
            vec![maven_path("org.lwjgl", "lwjgl", "3.3.3"), natives]
        );
    }

    #[test]
    fn keeps_classifier_variants_of_netty_style_artifact() {
        let base = if WIN_SEP { "\\" } else { "/" };
        let epoll = |classifier: &str| {
            format!(
                "project{p}libraries{p}io{p}netty{p}netty-transport-native-epoll{p}4.1.97.Final{p}netty-transport-native-epoll-4.1.97.Final-{c}.jar",
                p = base,
                c = classifier
            )
        };
        let classpath = vec![epoll("linux-aarch_64"), epoll("linux-x86_64")];
        let result = filter_classpath(classpath.clone());
        assert_eq!(result, classpath);
    }

    #[test]
    fn windows_separators_are_normalized() {
        let classpath = vec![
            to_os("project/libraries/org/ow2/asm/asm/9.1/asm-9.1.jar"),
            to_os("project\\libraries\\org\\ow2\\asm\\asm\\9.7\\asm-9.7.jar"),
        ];
        let result = filter_classpath(classpath);
        assert_eq!(
            result,
            vec![to_os(
                "project\\libraries\\org\\ow2\\asm\\asm\\9.7\\asm-9.7.jar"
            )]
        );
    }
}

mod for_loader_tests {
    use super::ArgumentsMap;
    use crate::test_support::{vanilla_project, LauncherDirGuard};
    use crate::utils::get_classpath_separator;

    #[tokio::test]
    async fn loader_map_expands_project_paths() {
        let dir = LauncherDirGuard::acquire("args_map_for_loader").await;
        let base = dir.project_dir("MapProj");

        let map =
            ArgumentsMap::for_loader(&vanilla_project("MapProj", "1.20.1")).expect("карта лоадера");

        assert_eq!(
            map.substitute_all(vec![
                "-DlibraryDirectory=${library_directory}".to_string(),
                "-Dnatives=${natives_directory}".to_string(),
                "--gameDir".to_string(),
                "${game_directory}".to_string(),
                "${assets_root}".to_string(),
            ]),
            vec![
                format!("-DlibraryDirectory={}", base.join("libraries").display()),
                format!("-Dnatives={}", base.join("natives").display()),
                "--gameDir".to_string(),
                base.display().to_string(),
                base.join("assets").display().to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn loader_map_expands_version_and_launcher_values() {
        let _dir = LauncherDirGuard::acquire("args_map_for_loader_version").await;

        let map = ArgumentsMap::for_loader(&vanilla_project("MapProj2", "1.12.2"))
            .expect("карта лоадера");

        assert_eq!(
            map.substitute_all(vec![
                "-DignoreList=client-extra,${version_name}.jar".to_string(),
                "${classpath_separator}".to_string(),
                "${launcher_version}".to_string(),
            ]),
            vec![
                "-DignoreList=client-extra,1.12.2.jar".to_string(),
                get_classpath_separator().to_string(),
                env!("CARGO_PKG_VERSION").to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn loader_map_expands_several_placeholders_in_one_arg() {
        let dir = LauncherDirGuard::acquire("args_map_for_loader_mixed").await;
        let base = dir.project_dir("MapProj3");

        let map = ArgumentsMap::for_loader(&vanilla_project("MapProj3", "1.20.1"))
            .expect("карта лоадера");

        assert_eq!(
            map.substitute_all(vec![
                "${library_directory}/a.jar${classpath_separator}${library_directory}/b.jar"
                    .to_string(),
            ]),
            vec![format!(
                "{}/a.jar{sep}{}/b.jar",
                base.join("libraries").display(),
                base.join("libraries").display(),
                sep = get_classpath_separator()
            )]
        );
    }

    #[tokio::test]
    async fn loader_map_leaves_session_placeholders_untouched() {
        let _dir = LauncherDirGuard::acquire("args_map_for_loader_session").await;

        let map = ArgumentsMap::for_loader(&vanilla_project("MapProj4", "1.12.2"))
            .expect("карта лоадера");

        assert_eq!(
            map.substitute_all(vec![
                "${auth_player_name}".to_string(),
                "${auth_uuid}".to_string(),
                "${auth_access_token}".to_string(),
                "${assets_index_name}".to_string(),
                "${classpath}".to_string(),
            ]),
            vec![
                "${auth_player_name}".to_string(),
                "${auth_uuid}".to_string(),
                "${auth_access_token}".to_string(),
                "${assets_index_name}".to_string(),
                "${classpath}".to_string(),
            ]
        );
    }
}

mod args_pipeline_tests {
    use super::{get_game_args, get_jvm_args, strip_classpath_args, ArgumentsMap};
    use crate::minecraft::process::validate_jvm_args;
    use crate::minecraft::structs::LaunchConfig;
    use crate::minecraft::vanilla::structs::VersionDetailsManifest;
    use std::path::PathBuf;

    fn launch_config() -> LaunchConfig {
        LaunchConfig {
            username: "Cordelia".to_string(),
            uuid: "uuid-1".to_string(),
            access_token: "token-1".to_string(),
            mc_version: "1.20.1".to_string(),
            game_dir: PathBuf::from("/game"),
            assets_dir: PathBuf::from("/game/assets"),
            libraries_dir: PathBuf::from("/game/libraries"),
            natives_dir: PathBuf::from("/game/natives"),
            jvm_sub_arg: vec!["-Xms512M".to_string(), "-Xmx4G".to_string()],
        }
    }

    fn modern_manifest() -> VersionDetailsManifest {
        serde_json::from_str(
            r#"{
                "id": "1.20.1",
                "downloads": {
                    "client": { "sha1": "abc", "size": 1, "url": "https://example.test/client.jar" }
                },
                "libraries": [],
                "assetIndex": { "id": "5", "sha1": "def", "size": 1, "url": "https://example.test/5.json", "totalSize": 1 },
                "assets": "5",
                "mainClass": "net.minecraft.client.main.Main",
                "minecraftArguments": null,
                "arguments": {
                    "game": ["--username", "${auth_player_name}", "--version", "${version_name}"],
                    "jvm": [
                        "-Djava.io.tmpdir=${natives_directory}",
                        { "rules": [{ "action": "allow", "os": { "name": "limacina-never" } }], "value": "-Dnever.allowed=true" },
                        "-cp",
                        "${classpath}"
                    ]
                },
                "javaVersion": { "component": "java-runtime-gamma", "majorVersion": 17 }
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn jvm_args_expand_placeholders_and_strip_classpath() {
        let config = launch_config();
        let args_map = ArgumentsMap::new(&config, "5", "release");
        let manifest = modern_manifest();

        let jvm_args = get_jvm_args(&manifest, &config, &args_map);

        assert!(jvm_args.contains(&"-Xms512M".to_string()));
        assert!(jvm_args.contains(&"-Xmx4G".to_string()));
        assert!(jvm_args.contains(&"-Djava.io.tmpdir=/game/natives".to_string()));
        assert!(!jvm_args.contains(&"-cp".to_string()));
        assert!(!jvm_args.iter().any(|arg| arg.contains("${classpath}")));
        assert!(!jvm_args.iter().any(|arg| arg.contains("never.allowed")));
    }

    #[test]
    fn game_args_expand_user_placeholders() {
        let config = launch_config();
        let args_map = ArgumentsMap::new(&config, "5", "release");
        let manifest = modern_manifest();

        let game_args = get_game_args(&manifest, &args_map);

        assert!(game_args.contains(&"--username".to_string()));
        assert!(game_args.contains(&"Cordelia".to_string()));
        assert!(game_args.contains(&"--version".to_string()));
        assert!(game_args.contains(&"1.20.1".to_string()));
    }

    #[test]
    fn jvm_args_fall_back_to_library_path_without_arguments() {
        let manifest: VersionDetailsManifest = serde_json::from_str(
            r#"{
                "id": "1.8.9",
                "downloads": {
                    "client": { "sha1": "abc", "size": 1, "url": "https://example.test/client.jar" }
                },
                "libraries": [],
                "assetIndex": { "id": "1.8", "sha1": "def", "size": 1, "url": "https://example.test/1.8.json", "totalSize": 1 },
                "assets": "1.8",
                "mainClass": "net.minecraft.client.main.Main",
                "minecraftArguments": "--username ${auth_player_name} --version ${version_name}"
            }"#,
        )
        .unwrap();
        let config = launch_config();
        let args_map = ArgumentsMap::new(&config, "1.8", "release");

        let jvm_args = get_jvm_args(&manifest, &config, &args_map);
        assert_eq!(
            jvm_args,
            vec![
                "-Xms512M".to_string(),
                "-Xmx4G".to_string(),
                "-Djava.library.path=/game/natives".to_string(),
            ]
        );

        let game_args = get_game_args(&manifest, &args_map);
        assert!(game_args.contains(&"Cordelia".to_string()));
        assert!(game_args.contains(&"1.20.1".to_string()));
    }

    #[test]
    fn placeholder_value_is_not_rescanned() {
        let mut config = launch_config();
        config.username = "${auth_access_token}".to_string();
        let args_map = ArgumentsMap::new(&config, "5", "release");

        let value = args_map.get_value_by_key("${auth_player_name}");

        assert_eq!(value, "${auth_access_token}");
    }

    #[test]
    fn unknown_placeholder_is_left_as_is() {
        let config = launch_config();
        let args_map = ArgumentsMap::new(&config, "5", "release");

        assert_eq!(
            args_map.get_value_by_key("--unknown${nope} --after"),
            "--unknown${nope} --after"
        );
    }

    #[test]
    fn version_type_flows_from_manifest_index() {
        let config = launch_config();
        let args_map = ArgumentsMap::new(&config, "5", "snapshot");

        assert_eq!(args_map.get_value_by_key("${version_type}"), "snapshot");
    }

    #[test]
    fn launcher_version_uses_cargo_package_version() {
        let config = launch_config();
        let args_map = ArgumentsMap::new(&config, "5", "release");

        assert_eq!(
            args_map.get_value_by_key("${launcher_version}"),
            env!("CARGO_PKG_VERSION")
        );
    }

    #[test]
    fn strip_classpath_args_removes_pairs_and_placeholders() {
        let args = vec![
            "-Xmx4G".to_string(),
            "-cp".to_string(),
            "libs.jar".to_string(),
            "-Dkeep=1".to_string(),
            "${classpath}".to_string(),
        ];

        assert_eq!(
            strip_classpath_args(args),
            vec!["-Xmx4G".to_string(), "-Dkeep=1".to_string()]
        );
    }

    #[test]
    fn user_debug_arg_reaches_jvm_args_and_is_caught_by_spawn_validator() {
        let mut config = launch_config();
        config.jvm_sub_arg.push("-javaagent:evil.jar".to_string());
        let args_map = ArgumentsMap::new(&config, "5", "release");
        let manifest = modern_manifest();

        let jvm_args = get_jvm_args(&manifest, &config, &args_map);

        assert!(
            jvm_args.contains(&"-javaagent:evil.jar".to_string()),
            "пользовательский аргумент должен пройти в итоговый список: {jvm_args:?}"
        );
        let error = validate_jvm_args(&jvm_args)
            .expect_err("пользовательский debug-аргумент должен быть отклонён");
        assert!(
            error.to_string().contains("-javaagent:evil.jar"),
            "ошибка должна называть аргумент: {error}"
        );
    }
}

mod paths_tests {
    use super::ArgumentsMap;
    use std::path::Path;

    #[test]
    fn with_paths_expands_all_directory_placeholders() {
        let map = ArgumentsMap::base().with_paths(
            "1.20.1",
            Path::new("/игры/проект"),
            Path::new("/игры/проект/assets"),
            Path::new("/игры/проект/natives"),
            Path::new("/игры/проект/libraries"),
        );

        assert_eq!(
            map.substitute_all(vec![
                "${version_name}".to_string(),
                "${game_directory}".to_string(),
                "${assets_root}".to_string(),
                "${natives_directory}".to_string(),
                "${library_directory}".to_string(),
            ]),
            vec![
                "1.20.1".to_string(),
                "/игры/проект".to_string(),
                "/игры/проект/assets".to_string(),
                "/игры/проект/natives".to_string(),
                "/игры/проект/libraries".to_string(),
            ]
        );
    }

    #[test]
    fn with_paths_overrides_previous_values_and_keeps_base_placeholders() {
        let map = ArgumentsMap::base()
            .with_paths(
                "old",
                Path::new("/old"),
                Path::new("/old/assets"),
                Path::new("/old/natives"),
                Path::new("/old/libraries"),
            )
            .with_paths(
                "",
                Path::new("/new"),
                Path::new("/new/assets"),
                Path::new("/new/natives"),
                Path::new("/new/libraries"),
            );

        assert_eq!(map.get_value_by_key("${version_name}"), "");
        assert_eq!(map.get_value_by_key("${game_directory}"), "/new");
        assert_eq!(
            map.get_value_by_key("${launcher_name}"),
            crate::utils::env_info::get_launcher_name()
        );
    }
}
