use std::path::PathBuf;

use crate::fs::atomic;
use crate::fs::local_dir;

const LIMIT: usize = 20;

fn path() -> PathBuf {
    local_dir().join("command_history.json")
}

pub fn load() -> Vec<String> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn record(name: &str) {
    let mut recent = load();
    super::ranking::remember(&mut recent, name, LIMIT);
    let Ok(text) = serde_json::to_string_pretty(&recent) else {
        return;
    };
    let file = path();
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = atomic::write(&file, text);
}
