use anyhow::Result;
use std::path::{Path, PathBuf};

use crate::utils::env_info::{available_cpu_cores, get_current_os};
use crate::utils::errors::LauncherError;
use crate::utils::hex;
use crate::{log_err, log_info};
use sha1::{Digest, Sha1};

const DISABLE_ATTACH_FLAG: &str = "-XX:+DisableAttachMechanism";

const CDS_MIN_JAVA_MAJOR: u32 = 19;
const ACTIVE_PROCESSOR_COUNT_MIN_JAVA_MAJOR: u32 = 10;
const CDS_CACHE_DIR: &str = "cache";
const CDS_ARCHIVE_PREFIX: &str = "app-";
const CDS_ARCHIVE_SUFFIX: &str = ".jsa";
const AUTO_CREATE_SHARED_ARCHIVE_FLAG: &str = "-XX:+AutoCreateSharedArchive";
const UNLOCK_DIAGNOSTIC_VM_OPTIONS_FLAG: &str = "-XX:+UnlockDiagnosticVMOptions";
const ALLOW_ARCHIVING_WITH_JAVA_AGENT_FLAG: &str = "-XX:+AllowArchivingWithJavaAgent";

const SIZE_JVM_FLAGS: &[&str] = &["-Xms", "-Xmx", "-Xmn", "-Xss"];

const MODULE_VALUE_OPTIONS: &[&str] = &[
    "-p",
    "--module-path",
    "--upgrade-module-path",
    "--limit-modules",
    "--add-modules",
    "--add-opens",
    "--add-exports",
    "--add-reads",
    "--patch-module",
    "--enable-native-access",
];

const EXTRA_JDK_VALUE_OPTIONS: &[&str] = &["--sun-misc-unsafe-memory-access"];

const ALLOWED_XX_VALUE_KEYS: &[&str] = &[
    "ActiveProcessorCount",
    "CompileThreshold",
    "CompressedClassSpaceSize",
    "ConcGCThreads",
    "G1HeapRegionSize",
    "G1HeapWastePercent",
    "G1MaxNewSizePercent",
    "G1MixedGCCountTarget",
    "G1MixedGCLiveThresholdPercent",
    "G1NewSizePercent",
    "G1PeriodicGCInterval",
    "G1ReservePercent",
    "G1RSetUpdatingPauseTimePercent",
    "InitialHeapSize",
    "InitialRAMPercentage",
    "InitiatingHeapOccupancyPercent",
    "MaxDirectMemorySize",
    "MaxGCPauseMillis",
    "MaxHeapFreeRatio",
    "MaxHeapSize",
    "MaxMetaspaceSize",
    "MaxNewSize",
    "MaxRAMPercentage",
    "MaxTenuringThreshold",
    "MetaspaceSize",
    "MinHeapFreeRatio",
    "MinHeapSize",
    "MinRAMPercentage",
    "NewRatio",
    "NewSize",
    "ParallelGCThreads",
    "ReservedCodeCacheSize",
    "SoftMaxHeapSize",
    "StackShadowPages",
    "SurvivorRatio",
    "TargetSurvivorRatio",
    "TrimNativeHeapInterval",
];

const ALLOWED_D_PROPERTY_KEYS: &[&str] = &[
    "file.encoding",
    "sun.jnu.encoding",
    "java.awt.headless",
    "java.io.tmpdir",
    "java.library.path",
    "java.net.preferIPv4Stack",
    "java.net.preferIPv6Addresses",
    "java.rmi.server.useCodebaseOnly",
    "jna.tmpdir",
    "org.lwjgl.system.SharedLibraryExtractPath",
    "io.netty.native.workdir",
    "sun.rmi.dgc.server.gcInterval",
    "sun.rmi.dgc.client.gcInterval",
    "user.timezone",
    "ignoreList",
    "mergeModules",
    "libraryDirectory",
    "os.name",
    "os.version",
];

const ALLOWED_D_PROPERTY_PREFIXES: &[&str] =
    &["forge.", "neoforge.", "minecraft.launcher.", "log4j2."];

const DENIED_D_PROPERTY_KEYS: &[&str] = &["log4j2.configurationFile"];

fn is_size_value(value: &str) -> bool {
    let digits = value
        .strip_suffix(|c: char| matches!(c, 'k' | 'K' | 'm' | 'M' | 'g' | 'G'))
        .unwrap_or(value);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

fn is_flag_name(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_bare_heap_dump_name(value: &str) -> bool {
    !value.is_empty() && !value.contains('/') && !value.contains('\\') && !value.contains("..")
}

fn is_allowed_jvm_arg(arg: &str) -> bool {
    if arg == "-XstartOnFirstThread" {
        return true;
    }
    if SIZE_JVM_FLAGS
        .iter()
        .any(|flag| arg.starts_with(flag) && is_size_value(&arg[flag.len()..]))
    {
        return true;
    }
    if let Some(rest) = arg
        .strip_prefix("-XX:+")
        .or_else(|| arg.strip_prefix("-XX:-"))
    {
        return is_flag_name(rest);
    }
    if let Some(rest) = arg.strip_prefix("-XX:") {
        let Some((key, value)) = rest.split_once('=') else {
            return false;
        };
        if !is_flag_name(key) {
            return false;
        }
        if key == "HeapDumpPath" {
            return is_bare_heap_dump_name(value);
        }
        return !value.is_empty() && ALLOWED_XX_VALUE_KEYS.contains(&key);
    }
    if let Some(rest) = arg.strip_prefix("-D") {
        let key = rest.split_once('=').map(|(k, _)| k).unwrap_or(rest);
        return !key.is_empty()
            && !DENIED_D_PROPERTY_KEYS
                .iter()
                .any(|denied| key.eq_ignore_ascii_case(denied))
            && (ALLOWED_D_PROPERTY_KEYS.contains(&key)
                || ALLOWED_D_PROPERTY_PREFIXES
                    .iter()
                    .any(|prefix| key.starts_with(prefix)));
    }
    if let Some((option, value)) = arg.split_once('=') {
        if EXTRA_JDK_VALUE_OPTIONS.contains(&option) {
            return !value.is_empty();
        }
    }
    MODULE_VALUE_OPTIONS.iter().any(|option| {
        arg.strip_prefix(option)
            .is_some_and(|value| value.starts_with('=') && value.len() > 1)
    })
}

pub(crate) fn validate_jvm_args(jvm_args: &[String]) -> Result<()> {
    let mut option_value_next = false;
    for arg in jvm_args {
        if option_value_next {
            option_value_next = false;
            continue;
        }
        if MODULE_VALUE_OPTIONS.contains(&arg.as_str()) {
            option_value_next = true;
            continue;
        }
        if is_allowed_jvm_arg(arg) {
            continue;
        }
        return Err(LauncherError::GameProcess(format!(
            "В JVM-аргументах проекта указан запрещённый параметр \"{arg}\": разрешены только параметры памяти, GC-тюнинга, системные свойства из списка, модульные и экстра-опции JDK. Удалите его в настройках проекта"
        ))
        .into());
    }
    Ok(())
}

fn cds_paths_supported_for(os: &str, game_dir: &Path, classpath: &[String]) -> bool {
    if os != "windows" {
        return true;
    }
    game_dir.to_string_lossy().is_ascii() && classpath.iter().all(|entry| entry.is_ascii())
}

pub(super) fn cds_archive_path(
    java_major: Option<u32>,
    game_dir: &Path,
    classpath: &[String],
    username: &str,
) -> Option<PathBuf> {
    let major = java_major?;
    if major < CDS_MIN_JAVA_MAJOR {
        return None;
    }
    if !cds_paths_supported_for(get_current_os(), game_dir, classpath) {
        log_info!(
            "CDS-ускорение отключено: в путях проекта есть символы вне ASCII, а дамп архива на Windows на них падает"
        );
        return None;
    }
    let cache_dir = game_dir.join(CDS_CACHE_DIR);
    if let Err(e) = std::fs::create_dir_all(&cache_dir) {
        log_err!(
            "Не удалось создать каталог кэша {:?} для CDS-архива: {}",
            cache_dir,
            e
        );
        return None;
    }
    let generation_dir = cache_dir.join(cds_classpath_tag(classpath));
    if let Err(e) = std::fs::create_dir_all(&generation_dir) {
        log_err!(
            "Не удалось создать каталог поколения CDS-кэша {:?}: {}",
            generation_dir,
            e
        );
        return None;
    }
    cds_remove_stale_generations(&cache_dir, &generation_dir);
    Some(generation_dir.join(format!(
        "{CDS_ARCHIVE_PREFIX}{}{CDS_ARCHIVE_SUFFIX}",
        cds_account_tag(username)
    )))
}

fn short_tag(parts: impl IntoIterator<Item = impl AsRef<[u8]>>) -> String {
    let mut hasher = Sha1::new();
    for part in parts {
        hasher.update(part.as_ref());
    }
    hex::to_hex(&hasher.finalize()[..4])
}

fn cds_classpath_tag(classpath: &[String]) -> String {
    let attrs = classpath
        .iter()
        .map(|entry| match std::fs::metadata(entry) {
            Ok(meta) => {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0);
                format!("{entry}|{}|{mtime}\n", meta.len())
            }
            Err(_) => format!("{entry}|missing\n"),
        });
    short_tag(attrs)
}

fn cds_account_tag(username: &str) -> String {
    short_tag([username])
}

fn cds_remove_stale_generations(cache_dir: &Path, current: &Path) {
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == current || !path.is_dir() {
            continue;
        }
        if let Err(e) = std::fs::remove_dir_all(&path) {
            log_err!(
                "Не удалось удалить устаревшее поколение CDS-кэша {:?}: {}",
                path,
                e
            );
        }
    }
}

pub(super) fn active_processor_count_flag(
    cpu_cores: Option<u16>,
    java_major: Option<u32>,
) -> Option<String> {
    let cores = cpu_cores?;
    if cores == 0 {
        log_info!("Ядра CPU: некорректное значение 0 в конфиге, флаг -XX:ActiveProcessorCount не ставится");
        return None;
    }
    let Some(major) = java_major else {
        log_info!("Ядра CPU: версия Java неизвестна, флаг -XX:ActiveProcessorCount не ставится");
        return None;
    };
    if major < ACTIVE_PROCESSOR_COUNT_MIN_JAVA_MAJOR {
        log_info!(
            "Ядра CPU: Java {major} не поддерживает -XX:ActiveProcessorCount (нужна Java 10+), флаг не ставится"
        );
        return None;
    }
    let available = available_cpu_cores().ok()?;
    let clamped = cores.min(available);
    if clamped != cores {
        log_info!("Ядра CPU: запрошено {cores}, доступно {available}, флаг ограничен до {clamped}");
    }
    Some(format!("-XX:ActiveProcessorCount={clamped}"))
}

pub(super) fn finalize_jvm_args(
    jvm_args: Vec<String>,
    authlib_agent: Option<String>,
    disable_attach: bool,
    cds_archive: Option<&Path>,
    cpu_flag: Option<String>,
) -> Result<Vec<String>> {
    super::validate_jvm_args(&jvm_args)?;
    let mut args = jvm_args;
    let has_agent = authlib_agent.is_some();
    if let Some(flag) = cpu_flag {
        args.insert(0, flag);
    }
    if let Some(agent) = authlib_agent {
        args.insert(0, agent);
    }
    if let Some(archive) = cds_archive {
        args.push(format!(
            "-XX:SharedArchiveFile={}",
            archive.to_string_lossy()
        ));
        args.push(AUTO_CREATE_SHARED_ARCHIVE_FLAG.to_string());
        if has_agent {
            args.push(UNLOCK_DIAGNOSTIC_VM_OPTIONS_FLAG.to_string());
            args.push(ALLOW_ARCHIVING_WITH_JAVA_AGENT_FLAG.to_string());
        }
    }
    if disable_attach {
        args.push(DISABLE_ATTACH_FLAG.to_string());
    }
    Ok(args)
}

#[cfg(test)]
mod tests;
