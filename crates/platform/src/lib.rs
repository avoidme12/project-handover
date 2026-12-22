//! Платформенные операции Handover AI: каталоги конфигурации и данных,
//! чтение и сохранение пользовательских настроек.
//!
//! Используются стандартные переменные окружения платформ:
//! * Linux/Unix — `XDG_CONFIG_HOME` / `XDG_DATA_HOME` (или `~/.config`, `~/.local/share`);
//! * Windows — `%APPDATA%` / `%LOCALAPPDATA%` (или `%USERPROFILE%\AppData\...`);
//! * macOS — `~/Library/Application Support/HandoverAI`.
//!
//! Если переменные окружения не заданы, используется предсказуемый
//! относительный каталог `.handover-ai` в текущей директории.
//! Секреты (API-ключи) здесь не хранятся.

pub mod linux;
pub mod macos;
pub mod windows;

use handover_core::models::ModePreference;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::Write as _;
use std::path::{Path, PathBuf};

#[cfg(all(unix, not(target_os = "macos")))]
use linux as current;
#[cfg(target_os = "macos")]
use macos as current;
#[cfg(target_os = "windows")]
use windows as current;

#[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
compile_error!("Handover AI поддерживает Windows, Linux/Unix и macOS");

/// Имя файла пользовательских настроек.
pub const SETTINGS_FILE_NAME: &str = "settings.json";

/// Имя файла с сохранённым API-ключом DeepSeek (хранится отдельно от
/// настроек, с ограниченными правами доступа на Unix).
pub const CREDENTIALS_FILE_NAME: &str = "credentials.json";

/// Пользовательские настройки Handover AI (общие для CLI и Desktop).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AppSettings {
    /// Режим анализа по умолчанию.
    #[serde(default)]
    pub default_mode: ModePreference,
}

/// Сохранённые учётные данные AI-провайдера.
///
/// `Debug` маскирует ключ, чтобы он случайно не попал в логи. Сериализация
/// используется только для записи локального файла `credentials.json`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct StoredCredentials {
    #[serde(default)]
    api_key: String,
}

impl StoredCredentials {
    /// Создать учётные данные (ключ обрезается по краям).
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into().trim().to_string(),
        }
    }

    /// Сохранённый ключ (для внутреннего использования).
    pub fn api_key(&self) -> &str {
        &self.api_key
    }

    /// Пусты ли учётные данные.
    pub fn is_empty(&self) -> bool {
        self.api_key.trim().is_empty()
    }
}

impl fmt::Debug for StoredCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredCredentials")
            .field("api_key", &"<redacted>")
            .finish()
    }
}

/// Ошибка платформенного слоя.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// Ошибка файловой системы.
    #[error("ошибка файловой системы: {0}")]
    Io(#[from] std::io::Error),
    /// Ошибка формата файла настроек или учётных данных.
    #[error("ошибка формата файла: {0}")]
    Serde(#[from] serde_json::Error),
    /// Некорректные входные данные.
    #[error("некорректные данные: {0}")]
    InvalidInput(String),
}

/// Каталог конфигурации приложения для текущей ОС.
pub fn config_dir() -> PathBuf {
    current::config_dir()
}

/// Каталог данных приложения для текущей ОС.
pub fn data_dir() -> PathBuf {
    current::data_dir()
}

/// Полный путь к файлу настроек (`<config_dir>/settings.json`).
pub fn config_file() -> PathBuf {
    config_dir().join(SETTINGS_FILE_NAME)
}

/// Полный путь к файлу сохранённых учётных данных
/// (`<config_dir>/credentials.json`).
pub fn credentials_file() -> PathBuf {
    config_dir().join(CREDENTIALS_FILE_NAME)
}

/// Имя текущей платформы (для диагностики и интерфейса).
pub fn platform_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Windows"
    }
    #[cfg(target_os = "macos")]
    {
        "macOS"
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "Linux/Unix"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    {
        "Unknown"
    }
}

/// Загрузить настройки из файла по умолчанию.
///
/// Отсутствующий файл или пустой файл — это настройки по умолчанию (не ошибка).
pub fn load_settings() -> Result<AppSettings, PlatformError> {
    load_settings_from(&config_file())
}

/// Сохранить настройки в файл по умолчанию (создаёт каталоги при необходимости).
pub fn save_settings(settings: &AppSettings) -> Result<PathBuf, PlatformError> {
    let path = config_file();
    save_settings_to(&path, settings)?;
    Ok(path)
}

/// Загрузить настройки из указанного файла.
pub fn load_settings_from(path: &Path) -> Result<AppSettings, PlatformError> {
    if !path.exists() {
        return Ok(AppSettings::default());
    }
    let text = std::fs::read_to_string(path)?;
    if text.trim().is_empty() {
        return Ok(AppSettings::default());
    }
    Ok(serde_json::from_str(&text)?)
}

/// Сохранить настройки в указанный файл (атомарно через временный файл рядом).
pub fn save_settings_to(path: &Path, settings: &AppSettings) -> Result<(), PlatformError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut content = serde_json::to_string_pretty(settings)?;
    content.push('\n');
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| SETTINGS_FILE_NAME.to_string());
    let temp_path = path.with_file_name(format!("{file_name}.tmp"));
    std::fs::write(&temp_path, content)?;
    if let Err(error) = std::fs::rename(&temp_path, path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error.into());
    }
    Ok(())
}

/// Загрузить сохранённый локально API-ключ (если он есть).
///
/// Отсутствующий или пустой файл — `Ok(None)`. Некорректный файл — ошибка.
pub fn load_stored_api_key() -> Result<Option<String>, PlatformError> {
    load_stored_api_key_from(&credentials_file())
}

/// Загрузить сохранённый API-ключ из указанного файла.
pub fn load_stored_api_key_from(path: &Path) -> Result<Option<String>, PlatformError> {
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path)?;
    if text.trim().is_empty() {
        return Ok(None);
    }
    let credentials: StoredCredentials = serde_json::from_str(&text)?;
    let key = credentials.api_key.trim();
    if key.is_empty() {
        Ok(None)
    } else {
        Ok(Some(key.to_string()))
    }
}

/// Сохранить API-ключ локально в файл по умолчанию.
///
/// На Unix файл создаётся с правами `0600` (только владелец) и заменяется
/// атомарно через временный файл. Ключ не должен быть пустым и не может
/// содержать пробелы/управляющие символы.
pub fn save_stored_api_key(api_key: &str) -> Result<PathBuf, PlatformError> {
    let path = credentials_file();
    save_stored_api_key_to(&path, api_key)?;
    Ok(path)
}

/// Сохранить API-ключ в указанный файл (см. [`save_stored_api_key`]).
pub fn save_stored_api_key_to(path: &Path, api_key: &str) -> Result<(), PlatformError> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err(PlatformError::InvalidInput(
            "API-ключ не может быть пустым".to_string(),
        ));
    }
    if key.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err(PlatformError::InvalidInput(
            "API-ключ не должен содержать пробелы и управляющие символы".to_string(),
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut content = serde_json::to_string_pretty(&StoredCredentials::new(key))?;
    content.push('\n');
    write_private_file(path, &content)
}

/// Удалить сохранённый локально API-ключ. Возвращает `true`, если файл был.
pub fn delete_stored_api_key() -> Result<bool, PlatformError> {
    delete_stored_api_key_at(&credentials_file())
}

/// Удалить сохранённый API-ключ по указанному пути.
pub fn delete_stored_api_key_at(path: &Path) -> Result<bool, PlatformError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Атомарная запись приватного файла: временный файл создаётся с правами
/// `0600` на Unix и переименовывается поверх целевого.
fn write_private_file(path: &Path, content: &str) -> Result<(), PlatformError> {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| CREDENTIALS_FILE_NAME.to_string());
    let temp_path = path.with_file_name(format!(".{file_name}.tmp"));
    let _ = std::fs::remove_file(&temp_path);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true).mode(0o600);
        let mut file = options.open(&temp_path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
    }

    if let Err(error) = std::fs::rename(&temp_path, path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn temp_dir(label: &str) -> PathBuf {
        let unique = format!(
            "handover-platform-test-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn linux_paths_follow_xdg_and_home_fallbacks() {
        let xdg = linux::config_dir_from(
            Some(OsString::from("/custom/config")),
            Some(OsString::from("/home/user")),
        );
        assert_eq!(xdg, PathBuf::from("/custom/config/handover-ai"));

        let home = linux::config_dir_from(None, Some(OsString::from("/home/user")));
        assert_eq!(home, PathBuf::from("/home/user/.config/handover-ai"));

        // Относительный XDG_CONFIG_HOME по спецификации XDG игнорируется.
        let relative = linux::config_dir_from(
            Some(OsString::from("relative/config")),
            Some(OsString::from("/home/user")),
        );
        assert_eq!(relative, PathBuf::from("/home/user/.config/handover-ai"));

        let data = linux::data_dir_from(None, Some(OsString::from("/home/user")));
        assert_eq!(data, PathBuf::from("/home/user/.local/share/handover-ai"));

        let fallback = linux::config_dir_from(None, None);
        assert!(fallback.ends_with(".handover-ai"));
    }

    #[test]
    fn windows_paths_use_appdata_and_localappdata() {
        let roaming = windows::config_dir_from(
            Some(OsString::from(r"C:\Users\dev\AppData\Roaming")),
            Some(OsString::from(r"C:\Users\dev")),
        );
        assert_eq!(
            roaming,
            PathBuf::from(r"C:\Users\dev\AppData\Roaming").join("HandoverAI")
        );

        let profile_fallback =
            windows::config_dir_from(None, Some(OsString::from(r"C:\Users\dev")));
        assert_eq!(
            profile_fallback,
            PathBuf::from(r"C:\Users\dev")
                .join("AppData")
                .join("Roaming")
                .join("HandoverAI")
        );

        let local =
            windows::data_dir_from(Some(OsString::from(r"C:\Users\dev\AppData\Local")), None);
        assert_eq!(
            local,
            PathBuf::from(r"C:\Users\dev\AppData\Local").join("HandoverAI")
        );

        let fallback = windows::config_dir_from(None, None);
        assert!(fallback.ends_with("HandoverAI"));
    }

    #[test]
    fn macos_paths_use_application_support() {
        let dir = macos::config_dir_from(Some(OsString::from("/Users/dev")));
        assert_eq!(
            dir,
            PathBuf::from("/Users/dev/Library/Application Support/HandoverAI")
        );
        assert_eq!(
            macos::data_dir_from(Some(OsString::from("/Users/dev"))),
            dir
        );
        let fallback = macos::config_dir_from(None);
        assert!(fallback.ends_with("HandoverAI"));
    }

    #[test]
    fn settings_roundtrip_and_missing_file_defaults() {
        let dir = temp_dir("settings");
        let path = dir.join("nested").join(SETTINGS_FILE_NAME);

        let missing = load_settings_from(&path).expect("missing settings are default");
        assert_eq!(missing, AppSettings::default());
        assert_eq!(missing.default_mode, ModePreference::Auto);

        let settings = AppSettings {
            default_mode: ModePreference::Deterministic,
        };
        save_settings_to(&path, &settings).expect("save settings");
        assert!(path.exists());
        assert!(!path.with_file_name("settings.json.tmp").exists());

        let loaded = load_settings_from(&path).expect("load settings");
        assert_eq!(loaded, settings);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_settings_file_returns_error() {
        let dir = temp_dir("invalid");
        let path = dir.join(SETTINGS_FILE_NAME);
        std::fs::write(&path, "{ not valid json").expect("write invalid settings");
        assert!(load_settings_from(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stored_api_key_roundtrip_and_delete() {
        let dir = temp_dir("credentials");
        let path = dir.join("nested").join(CREDENTIALS_FILE_NAME);
        assert_eq!(load_stored_api_key_from(&path).expect("нет файла"), None);

        save_stored_api_key_to(&path, "  sk-test-12345  ").expect("сохранить ключ");
        assert_eq!(
            load_stored_api_key_from(&path).expect("загрузить ключ"),
            Some("sk-test-12345".to_string())
        );
        // Временный файл не остаётся после атомарной замены.
        assert!(!dir
            .join("nested")
            .join(format!(".{CREDENTIALS_FILE_NAME}.tmp"))
            .exists());

        // Повторное сохранение заменяет ключ.
        save_stored_api_key_to(&path, "sk-test-67890").expect("перезаписать ключ");
        assert_eq!(
            load_stored_api_key_from(&path).expect("загрузить ключ"),
            Some("sk-test-67890".to_string())
        );

        assert!(delete_stored_api_key_at(&path).expect("удалить ключ"));
        assert!(!delete_stored_api_key_at(&path).expect("повторное удаление"));
        assert_eq!(
            load_stored_api_key_from(&path).expect("после удаления"),
            None
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn stored_api_key_file_has_owner_only_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("credentials-mode");
        let path = dir.join(CREDENTIALS_FILE_NAME);
        save_stored_api_key_to(&path, "sk-test-12345").expect("сохранить ключ");
        let mode = std::fs::metadata(&path)
            .expect("метаданные")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "ключ должен быть доступен только владельцу");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stored_api_key_validation_and_debug_redaction() {
        let dir = temp_dir("credentials-invalid");
        let path = dir.join(CREDENTIALS_FILE_NAME);
        assert!(matches!(
            save_stored_api_key_to(&path, "   "),
            Err(PlatformError::InvalidInput(_))
        ));
        assert!(matches!(
            save_stored_api_key_to(&path, "sk-key with space"),
            Err(PlatformError::InvalidInput(_))
        ));
        assert!(matches!(
            save_stored_api_key_to(&path, "sk-key\nwith-newline"),
            Err(PlatformError::InvalidInput(_))
        ));
        assert!(!path.exists());

        let credentials = StoredCredentials::new("sk-super-secret");
        let debug = format!("{credentials:?}");
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("sk-super-secret"));
        assert_eq!(credentials.api_key(), "sk-super-secret");
        assert!(!credentials.is_empty());

        std::fs::write(&path, "{ broken").expect("записать битый файл");
        assert!(load_stored_api_key_from(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
