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

pub fn fill_if_blank(defaults: &str) -> io::Result<()> {
    let path = settings_path();
    let blank = match fs::read_to_string(&path) {
        Ok(content) => {
            content.split_whitespace().collect::<String>() == "{}" || content.trim().is_empty()
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => true,
        Err(err) => return Err(err),
    };
    if blank {
        fs::create_dir_all(config_dir())?;
        atomic::write(&path, defaults)?;
    }
    Ok(())
}

pub fn read() -> String {
    fs::read_to_string(settings_path()).unwrap_or_default()
}

pub fn write(content: &str) -> io::Result<()> {
    atomic::write(&settings_path(), content)
}
