use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::variable::Variable;

const SEPARATOR: char = '\u{1f}';

static LOCK: Mutex<()> = Mutex::new(());

fn store_path() -> PathBuf {
    super::folders::local_dir().join("secrets.json")
}

fn load() -> BTreeMap<String, String> {
    std::fs::read_to_string(store_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save(values: &BTreeMap<String, String>) {
    let path = store_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_vec_pretty(values) {
        let _ = super::atomic::write(&path, text);
    }
}

pub fn place_of(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    path.trim_end_matches('/').to_lowercase()
}

fn key(place: &str, variable: &Variable) -> String {
    format!("{place}{SEPARATOR}{}{SEPARATOR}{}", variable.environment, variable.key.trim())
}

fn prefix(place: &str) -> String {
    format!("{place}{SEPARATOR}")
}

pub fn fill(place: &Path, variables: &mut [Variable]) {
    if !variables.iter().any(|variable| variable.secret) {
        return;
    }
    let place = place_of(place);
    let stored = load();
    for variable in variables.iter_mut().filter(|variable| variable.secret) {
        if let Some(value) = stored.get(&key(&place, variable)) {
            variable.value = value.clone();
        }
    }
}

pub fn keep(place: &Path, variables: &[Variable]) -> Vec<Variable> {
    let place = place_of(place);
    let _guard = LOCK.lock();
    let mut stored = load();
    let before = stored.clone();
    let own = prefix(&place);
    stored.retain(|name, _| !name.starts_with(&own));
    for variable in variables.iter().filter(|variable| variable.secret && !variable.value.is_empty()) {
        stored.insert(key(&place, variable), variable.value.clone());
    }
    if stored != before {
        save(&stored);
    }
    variables
        .iter()
        .cloned()
        .map(|mut variable| {
            if variable.secret {
                variable.value.clear();
            }
            variable
        })
        .collect()
}

pub fn moved(from: &Path, to: &Path) {
    let from = place_of(from);
    let to = place_of(to);
    let _guard = LOCK.lock();
    let mut stored = load();
    let moving: Vec<(String, String)> = stored
        .iter()
        .filter(|(name, _)| name.starts_with(&from) && is_inside(&name[from.len()..]))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    if moving.is_empty() {
        return;
    }
    for (name, value) in moving {
        stored.remove(&name);
        stored.insert(format!("{to}{}", &name[from.len()..]), value);
    }
    save(&stored);
}

fn is_inside(rest: &str) -> bool {
    rest.starts_with('/') || rest.starts_with(SEPARATOR)
}
