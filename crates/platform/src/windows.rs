//! Пути для Windows: `%APPDATA%\HandoverAI` и `%LOCALAPPDATA%\HandoverAI`.

use std::ffi::OsString;
use std::path::PathBuf;

const APP_DIR: &str = "HandoverAI";

/// Каталог конфигурации (Roaming) по переданным значениям окружения.
pub fn config_dir_from(appdata: Option<OsString>, userprofile: Option<OsString>) -> PathBuf {
    if let Some(value) = appdata {
        if !value.is_empty() {
            return PathBuf::from(value).join(APP_DIR);
        }
    }
    if let Some(profile) = userprofile {
        if !profile.is_empty() {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Roaming")
                .join(APP_DIR);
        }
    }
    PathBuf::from(APP_DIR)
}

/// Каталог данных (Local) по переданным значениям окружения.
pub fn data_dir_from(localappdata: Option<OsString>, userprofile: Option<OsString>) -> PathBuf {
    if let Some(value) = localappdata {
        if !value.is_empty() {
            return PathBuf::from(value).join(APP_DIR);
        }
    }
    if let Some(profile) = userprofile {
        if !profile.is_empty() {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join(APP_DIR);
        }
    }
    PathBuf::from(APP_DIR)
}

/// Каталог конфигурации для текущего процесса.
pub fn config_dir() -> PathBuf {
    config_dir_from(std::env::var_os("APPDATA"), std::env::var_os("USERPROFILE"))
}

/// Каталог данных для текущего процесса.
pub fn data_dir() -> PathBuf {
    data_dir_from(
        std::env::var_os("LOCALAPPDATA"),
        std::env::var_os("USERPROFILE"),
    )
}
