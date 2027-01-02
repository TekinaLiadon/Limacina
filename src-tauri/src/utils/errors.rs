use anyhow::{anyhow, Result};

#[derive(Debug, thiserror::Error)]
pub enum LauncherError {
    #[error("Проект не выбран")]
    ProjectNotSelected,
    #[error("Введите название профиля")]
    ProjectNameEmpty,
    #[error("Название профиля не должно быть длиннее 64 символов")]
    ProjectNameTooLong,
    #[error("Название профиля не должно содержать символы / \\ : * ? \" < > | и точку")]
    ProjectNameInvalidChars,
    #[error("Название \"config\" зарезервировано")]
    ProjectNameReserved,
    #[error("Профиль \"{0}\" уже существует")]
    ProjectExists(String),
    #[error("Проект \"{0}\" прописан в сборке лаунчера и не может быть удалён")]
    ProjectProtected(String),
    #[error(
        "Проект \"{0}\" нельзя удалить: запущена игра ({1}), завершите её и повторите удаление"
    )]
    ProjectGameRunning(String, String),
    #[error("Настройки относятся к проекту \"{0}\", а активен \"{1}\". Перезагрузите настройки.")]
    ProjectSettingsMismatch(String, String),
    #[error("Одиночный профиль: {0}")]
    OfflineProfile(String),
    #[error("Нет активной сессии. Войдите в аккаунт.")]
    NoSession,
    #[error("Нет сохранённых учётных данных для \"{0}\", войдите с паролем")]
    NoSavedCredentials(String),
    #[error("Не указан адрес сервера")]
    ServerUrlMissing,
    #[error("Офлайн-сборка: сервер обновлений не настроен")]
    UpdateServerMissing,
    #[error("Версия v{0} отсутствует на сервере")]
    UpdateVersionMissing(String),
    #[error("Лоадер не выбран")]
    LoaderNotSelected,
    #[error("Хеш файла не совпал с ожидаемым: {0}")]
    HashMismatch(String),
    #[error("Размер файла превысил ожидаемый: {0}")]
    SizeLimit(String),
    #[error("Некорректное имя файла мода: {0}")]
    InvalidModFilename(String),
    #[error("Конфиг профиля повреждён, загружены настройки по умолчанию")]
    ConfigCorrupt,
    #[error("Ошибка файловой системы: {0}")]
    DiskIo(String),
    #[error("Не удалось обработать манифест: {0}")]
    ManifestParse(String),
    #[error("Java: {0}")]
    Java(String),
    #[error("Сервер авторизации: {0}")]
    AuthServer(String),
    #[error("Сервер лаунчера: {0}")]
    LauncherServer(String),
    #[error("Ошибка загрузки файлов игры: {0}")]
    GameDownload(String),
    #[error("Установка лоадера не удалась: {0}")]
    LoaderSetup(String),
    #[error("Не удалось запустить игру: {0}")]
    GameProcess(String),
    #[error("Установка или запуск уже выполняются, дождитесь завершения")]
    LaunchInProgress,
    #[error("Ошибка обновления: {0}")]
    Update(String),
    #[error("Modrinth: {0}")]
    Modrinth(String),
    #[error("Хранилище учётных данных: {0}")]
    CredentialsStorage(String),
    #[error("Настройки игры: {0}")]
    GameOptions(String),
    #[error("Модель игрока: {0}")]
    PlayerModel(String),
    #[error("Аватар Figura «{0}» уже существует")]
    FiguraAvatarExists(String),
    #[error("Загрузка отменена")]
    Cancelled,
    #[error("Офлайн-режим: {0}")]
    Offline(String),
    #[error("Введите ник")]
    UsernameEmpty,
    #[error("Пароль должен быть не короче 6 символов")]
    PasswordTooShort,
    #[error("Новый пароль совпадает с текущим")]
    PasswordUnchanged,
    #[error("{0}")]
    InvalidInput(String),
    #[error("Сессия принадлежит проекту \"{0}\", а запускается \"{1}\". Перезайдите в аккаунт.")]
    SessionMismatch(String, String),
    #[error("Не удалось скачать файл: {0}")]
    Download(String),
    #[error("{0}")]
    Http(String),
    #[error("{message}")]
    HttpStatus { status: u16, message: String },
}

impl LauncherError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::ProjectNotSelected => "project_not_selected",
            Self::ProjectNameEmpty
            | Self::ProjectNameTooLong
            | Self::ProjectNameInvalidChars
            | Self::ProjectNameReserved => "invalid_project_name",
            Self::ProjectExists(_) => "project_exists",
            Self::ProjectProtected(_) => "project_protected",
            Self::ProjectGameRunning(_, _) => "project_game_running",
            Self::ProjectSettingsMismatch(_, _) => "project_settings_mismatch",
            Self::OfflineProfile(_) => "offline_profile",
            Self::NoSession => "auth_no_session",
            Self::NoSavedCredentials(_) => "auth_no_saved_credentials",
            Self::ServerUrlMissing => "server_url_missing",
            Self::UpdateServerMissing => "update_server_missing",
            Self::UpdateVersionMissing(_) => "update_version_missing",
            Self::LoaderNotSelected => "loader_not_selected",
            Self::HashMismatch(_) => "hash_mismatch",
            Self::SizeLimit(_) => "size_limit",
            Self::InvalidModFilename(_) => "invalid_mod_filename",
            Self::ConfigCorrupt => "config_corrupt",
            Self::DiskIo(_) => "disk_io",
            Self::ManifestParse(_) => "manifest_parse",
            Self::Java(_) => "java",
            Self::AuthServer(_) => "auth_server",
            Self::LauncherServer(_) => "launcher_server",
            Self::GameDownload(_) => "game_download",
            Self::LoaderSetup(_) => "loader_setup",
            Self::GameProcess(_) => "game_process",
            Self::LaunchInProgress => "launch_in_progress",
            Self::Update(_) => "update",
            Self::Modrinth(_) => "modrinth",
            Self::CredentialsStorage(_) => "auth_storage",
            Self::GameOptions(_) => "game_options",
            Self::PlayerModel(_) => "player_model",
            Self::FiguraAvatarExists(_) => "figura_avatar_exists",
            Self::Cancelled => "cancelled",
            Self::Offline(_) => "offline",
            Self::UsernameEmpty => "invalid_username",
            Self::PasswordTooShort | Self::PasswordUnchanged => "invalid_password",
            Self::InvalidInput(_) => "invalid_input",
            Self::SessionMismatch(_, _) => "auth_session_mismatch",
            Self::Download(_) => "download",
            Self::Http(_) => "http",
            Self::HttpStatus { .. } => "http_status",
        }
    }

    fn is_generic(&self) -> bool {
        matches!(
            self,
            Self::Download(_) | Self::Http(_) | Self::HttpStatus { .. }
        )
    }

    pub fn in_chain(error: &anyhow::Error) -> Option<&Self> {
        error.chain().find_map(|cause| cause.downcast_ref::<Self>())
    }

    pub fn has_status(error: &anyhow::Error, status: u16) -> bool {
        error.chain().any(|cause| {
            matches!(
                cause.downcast_ref::<Self>(),
                Some(Self::HttpStatus { status: actual, .. }) if *actual == status
            )
        })
    }

    pub fn is_unauthorized(error: &anyhow::Error) -> bool {
        Self::has_status(error, 401)
    }

    pub fn is_cancelled_error(error: &anyhow::Error) -> bool {
        error
            .chain()
            .any(|cause| matches!(cause.downcast_ref::<Self>(), Some(Self::Cancelled)))
    }

    pub fn classify<T>(result: Result<T>, wrap: impl FnOnce(String) -> Self) -> Result<T> {
        result.map_err(|e| {
            if Self::in_chain(&e).is_some_and(|typed| !typed.is_generic()) {
                return e;
            }
            anyhow!(wrap(format!("{:#}", e)))
        })
    }
}

pub const INTERNAL_ERROR_CODE: &str = "internal";

#[cfg(test)]
mod tests;
