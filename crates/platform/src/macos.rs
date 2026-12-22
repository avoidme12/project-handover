//! Пути для macOS: `~/Library/Application Support/HandoverAI`.

use std::ffi::OsString;
use std::path::PathBuf;

const APP_DIR: &str = "HandoverAI";

/// Каталог конфигурации по переданному значению `HOME`.
pub fn config_dir_from(home: Option<OsString>) -> PathBuf {
    match home {
        Some(value) if !value.is_empty() => PathBuf::from(value)
            .join("Library")
            .join("Application Support")
            .join(APP_DIR),
        _ => PathBuf::from(APP_DIR),
    }
}

/// Каталог данных по переданному значению `HOME`.
/// На macOS конфигурация и данные приложения хранятся в Application Support.
pub fn data_dir_from(home: Option<OsString>) -> PathBuf {
    config_dir_from(home)
}

/// Каталог конфигурации для текущего процесса.
pub fn config_dir() -> PathBuf {
    config_dir_from(std::env::var_os("HOME"))
}

/// Каталог данных для текущего процесса.
pub fn data_dir() -> PathBuf {
    data_dir_from(std::env::var_os("HOME"))
}
