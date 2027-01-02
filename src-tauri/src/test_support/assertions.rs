use std::any::Any;

use sha1::{Digest, Sha1};
use sha2::{Sha256, Sha512};

use crate::minecraft::structs::GameConfig;
use crate::utils::step_events::StepEvent;

pub fn assert_loader_config_common(config: &GameConfig, libraries_dir: &std::path::Path) {
    assert!(config
        .jvm_args
        .contains(&format!("-DlibraryDirectory={}", libraries_dir.display())));
    assert!(config
        .jvm_args
        .contains(&"-Djava.net.preferIPv6Addresses=system".to_string()));
    assert!(!config.jvm_args.contains(&"-cp".to_string()));
    assert!(config.game_args.contains(&"--launchTarget".to_string()));
    assert!(config.game_args.contains(&"forgeclient".to_string()));
}

pub fn assert_no_loader_placeholders(config: &GameConfig) {
    assert!(
        !config
            .jvm_args
            .iter()
            .chain(config.game_args.iter())
            .any(|arg| arg.contains("${")),
        "плейсхолдеры лоадера должны быть раскрыты: {:?} / {:?}",
        config.jvm_args,
        config.game_args
    );
}

pub fn assert_user_jvm_args_survive_validation(config: &GameConfig) {
    assert!(
        config.jvm_args.contains(&"-Xdebug".to_string()),
        "пользовательский аргумент должен пройти через конфиг лоадера: {:?}",
        config.jvm_args
    );
    let error = crate::minecraft::process::validate_jvm_args(&config.jvm_args)
        .expect_err("пользовательский debug-аргумент должен быть отклонён");
    assert!(
        error.to_string().contains("-Xdebug"),
        "ошибка должна называть аргумент: {error}"
    );
}

pub fn step_event_id(event: &StepEvent) -> &str {
    match event {
        StepEvent::Started { id, .. }
        | StepEvent::Progress { id, .. }
        | StepEvent::Detail { id, .. }
        | StepEvent::Finished { id, .. }
        | StepEvent::Failed { id, .. } => id,
    }
}

pub fn panic_payload_text(payload: Box<dyn Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_string();
    }
    String::new()
}

pub fn sha1_hex(data: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(data);
    crate::utils::hex::digest_hex(hasher.finalize())
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    crate::utils::hex::digest_hex(hasher.finalize())
}

pub fn sha512_hex(data: &[u8]) -> String {
    let mut hasher = Sha512::new();
    hasher.update(data);
    crate::utils::hex::digest_hex(hasher.finalize())
}
