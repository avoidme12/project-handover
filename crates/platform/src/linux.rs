//! Пути для Linux и других Unix-систем (XDG Base Directory Specification).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

const APP_DIR: &str = "handover-ai";

/// Вернуть корневой каталог XDG (или `~/...`), если его можно определить.
fn xdg_root(
    variable: Option<OsString>,
    home: Option<OsString>,
    fallback_suffix: &[&str],
) -> Option<PathBuf> {
    if let Some(value) = variable {
        if !value.is_empty() && Path::new(&value).is_absolute() {
            return Some(PathBuf::from(value));
        }
    }
    if let Some(home) = home {
        if !home.is_empty() {
            let mut root = PathBuf::from(home);
            for part in fallback_suffix {
                root.push(part);
            }
            return Some(root);
        }
    }
    None
}

/// Каталог конфигурации по переданным значениям окружения.
pub fn config_dir_from(xdg_config_home: Option<OsString>, home: Option<OsString>) -> PathBuf {
    xdg_root(xdg_config_home, home, &[".config"])
        .map(|root| root.join(APP_DIR))
        .unwrap_or_else(|| PathBuf::from(".handover-ai"))
}

/// Каталог данных по переданным значениям окружения.
pub fn data_dir_from(xdg_data_home: Option<OsString>, home: Option<OsString>) -> PathBuf {
    xdg_root(xdg_data_home, home, &[".local", "share"])
        .map(|root| root.join(APP_DIR))
        .unwrap_or_else(|| PathBuf::from(".handover-ai"))
}

/// Каталог конфигурации для текущего процесса.
pub fn config_dir() -> PathBuf {
    config_dir_from(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

/// Каталог данных для текущего процесса.
pub fn data_dir() -> PathBuf {
    data_dir_from(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}
