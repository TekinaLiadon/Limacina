use super::walk_error_message;

#[test]
fn walk_error_message_formats_directory_error_with_path() {
    let error = anyhow::Error::new(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "denied",
    ))
    .context("\"/tmp/mods\"");

    assert_eq!(
        walk_error_message(&error),
        "Не удалось открыть папку синхронизации \"/tmp/mods\": denied"
    );
}

#[test]
fn walk_error_message_formats_entry_error_without_path() {
    let error = anyhow::Error::new(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "denied",
    ));

    assert_eq!(
        walk_error_message(&error),
        "Не удалось прочитать запись в папке синхронизации: denied"
    );
}
