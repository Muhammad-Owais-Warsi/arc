use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use crate::env::Environment;

fn workspace_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".arc")
        .join("workspace.json")
}

fn env_file_path() -> Option<PathBuf> {
    let data: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(workspace_path()).ok()?).ok()?;
    let path = data
        .get("active_workspace")?
        .get("path")?
        .as_str()?;
    if path.is_empty() {
        return None;
    }
    Some(PathBuf::from(path).join(".arc").join("environments.json"))
}

fn default_data() -> serde_json::Value {
    serde_json::json!({
        "active_environment": "local",
        "environments": [
            {"name": "local", "variables": []},
            {"name": "production", "variables": []}
        ]
    })
}

fn empty_data() -> serde_json::Value {
    serde_json::json!({
        "active_environment": "",
        "environments": []
    })
}

fn read_data() -> serde_json::Value {
    let Some(path) = env_file_path() else {
        return empty_data();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_else(default_data)
}

fn write_data(data: &serde_json::Value) {
    let Some(path) = env_file_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(content) = serde_json::to_string_pretty(data) {
        let _ = fs::write(path, content);
    }
    invalidate();
}

fn environments_from(data: &serde_json::Value) -> Vec<Environment> {
    data.get("environments")
        .and_then(|e| serde_json::from_value(e.clone()).ok())
        .unwrap_or_default()
}

pub fn read_environments() -> String {
    serde_json::to_string_pretty(&environments_from(&read_data())).unwrap_or_else(|_| "[]".into())
}

pub fn write_environments(json_str: &str) {
    let Ok(envs) = serde_json::from_str::<serde_json::Value>(json_str) else {
        return;
    };
    let mut data = read_data();
    data["environments"] = envs;
    write_data(&data);
}

pub fn read_active() -> String {
    if let Ok(guard) = active_cache().read() {
        if let Some(name) = guard.as_ref() {
            return name.clone();
        }
    }
    let name = read_data()
        .get("active_environment")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if let Ok(mut guard) = active_cache().write() {
        *guard = Some(name.clone());
    }
    name
}

pub fn save_active(name: &str) {
    let mut data = read_data();
    data["active_environment"] = serde_json::json!(name);
    write_data(&data);
}

pub fn delete(name: &str) {
    let mut data = read_data();
    let mut envs = environments_from(&data);
    envs.retain(|e| e.name != name);
    data["environments"] = serde_json::to_value(&envs).unwrap_or_default();
    write_data(&data);

    if read_active() == name {
        let new_active = envs.first().map(|e| e.name.clone()).unwrap_or_default();
        save_active(&new_active);
    }
}

pub fn rename(old_name: &str, new_name: &str) {
    let mut data = read_data();
    let mut envs = environments_from(&data);
    if let Some(env) = envs.iter_mut().find(|e| e.name == old_name) {
        env.name = new_name.to_string();
    }
    data["environments"] = serde_json::to_value(&envs).unwrap_or_default();
    write_data(&data);

    if read_active() == old_name {
        save_active(new_name);
    }
}

pub fn init_workspace(path: &str) {
    if path.is_empty() {
        return;
    }
    let env_path = PathBuf::from(path).join(".arc").join("environments.json");
    if !env_path.exists() {
        if let Some(parent) = env_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(
            &env_path,
            serde_json::to_string_pretty(&default_data()).unwrap_or_default(),
        );
    }
    invalidate();
}

static VARS_CACHE: OnceLock<RwLock<Option<HashMap<String, String>>>> = OnceLock::new();
static ACTIVE_CACHE: OnceLock<RwLock<Option<String>>> = OnceLock::new();

fn active_cache() -> &'static RwLock<Option<String>> {
    ACTIVE_CACHE.get_or_init(|| RwLock::new(None))
}

fn vars_cache() -> &'static RwLock<Option<HashMap<String, String>>> {
    VARS_CACHE.get_or_init(|| RwLock::new(None))
}

pub fn invalidate() {
    if let Ok(mut guard) = vars_cache().write() {
        *guard = None;
    }
    if let Ok(mut guard) = active_cache().write() {
        *guard = None;
    }
}

fn load_active_vars() -> HashMap<String, String> {
    let data = read_data();
    let active = data
        .get("active_environment")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    environments_from(&data)
        .into_iter()
        .find(|e| e.name == active)
        .map(|e| {
            e.variables
                .iter()
                .filter(|v| v.active)
                .map(|v| (v.key.clone(), v.value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn with_active_vars<R>(f: impl FnOnce(&HashMap<String, String>) -> R) -> R {
    if let Ok(guard) = vars_cache().read() {
        if let Some(vars) = guard.as_ref() {
            return f(vars);
        }
    }
    let loaded = load_active_vars();
    let result = f(&loaded);
    if let Ok(mut guard) = vars_cache().write() {
        *guard = Some(loaded);
    }
    result
}

pub fn active_var_names() -> Vec<String> {
    with_active_vars(|vars| vars.keys().cloned().collect())
}

pub fn lookup(name: &str) -> Option<String> {
    with_active_vars(|vars| vars.get(name).cloned())
}

pub fn active_vars() -> HashMap<String, String> {
    with_active_vars(|vars| vars.clone())
}

pub fn all_variable_spans(text: &str) -> Vec<(usize, usize, String)> {
    scan_spans(text)
}

pub fn is_defined(name: &str) -> bool {
    with_active_vars(|vars| vars.contains_key(name))
}

fn scan_spans(text: &str) -> Vec<(usize, usize, String)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'{' && bytes[i + 1] == b'{' {
            let start = i;
            let mut j = i + 2;
            let mut found = None;
            while j + 1 < bytes.len() {
                if bytes[j] == b'}' && bytes[j + 1] == b'}' {
                    found = Some(j + 2);
                    break;
                }
                // Variables are single-line; stop at newline/control.
                if bytes[j] == b'\n' || bytes[j] == b'\r' {
                    break;
                }
                j += 1;
            }
            if let Some(end) = found {
                let name = text[start + 2..end - 2].trim().to_string();
                if !name.is_empty() && !name.chars().any(|c| c.is_control()) {
                    out.push((start, end, name));
                }
                i = end;
                continue;
            }
            i += 2;
            continue;
        }
        // Advance by one UTF-8 char to keep byte indices valid.
        let ch_len = text[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        i += ch_len;
    }
    out
}

pub fn interpolate(input: &str) -> String {
    with_active_vars(|vars| {
        if vars.is_empty() {
            return input.to_string();
        }
        let spans = scan_spans(input);
        if spans.is_empty() {
            return input.to_string();
        }
        let mut out = String::with_capacity(input.len());
        let mut last = 0;
        for (start, end, name) in spans {
            if let Some(value) = vars.get(&name) {
                out.push_str(&input[last..start]);
                out.push_str(value);
                last = end;
            }
        }
        out.push_str(&input[last..]);
        out
    })
}
