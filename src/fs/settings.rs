use std::fs;
use std::io;
use std::path::PathBuf;

use super::atomic;

fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".arc")
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn path() -> PathBuf {
    settings_path()
}

pub fn ensure_exists(default_content: &str) -> io::Result<PathBuf> {
    let path = settings_path();
    if !path.exists() {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        atomic::write(&path, default_content)?;
    }
    Ok(path)
}

pub fn read() -> String {
    fs::read_to_string(settings_path()).unwrap_or_default()
}

pub fn write(content: &str) -> io::Result<()> {
    atomic::write(&settings_path(), content)
}
