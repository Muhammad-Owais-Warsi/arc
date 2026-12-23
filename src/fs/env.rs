use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use serde::{Deserialize, Serialize};

use super::atomic;
use super::format;
use super::request::KeyValue;
use crate::env::Environment;

#[derive(Default, Serialize, Deserialize)]
struct Document {
    #[serde(default)]
    active_environment: String,
    #[serde(default)]
    environments: Vec<Environment>,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

impl Document {
    fn starter() -> Self {
        Self {
            active_environment: "local".into(),
            environments: ["local", "production"].map(Environment::named).into(),
            extra: Default::default(),
        }
    }

    fn parse(content: &str) -> Option<Self> {
        let value = serde_json::from_str(content.trim_start_matches('\u{feff}')).ok()?;
        serde_json::from_value(format::upgrade(value, format::UPGRADES)).ok()
    }

    fn find_or_add(&mut self, name: &str) -> &mut Environment {
        let index = self
            .environments
            .iter()
            .position(|env| env.name == name)
            .unwrap_or_else(|| {
                self.environments.push(Environment::named(name));
                self.environments.len() - 1
            });
        &mut self.environments[index]
    }
}

fn workspace_path() -> PathBuf {
    super::folders::config_dir().join("workspace.json")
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

fn read_document() -> Document {
    let Some(path) = env_file_path() else {
        return Document::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|content| Document::parse(&content))
        .unwrap_or_else(Document::starter)
}

fn write_document(path: &std::path::Path, document: &Document) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let value = serde_json::to_value(document).map_err(io::Error::other)?;
    let content = serde_json::to_vec_pretty(&format::stamp(value)).map_err(io::Error::other)?;
    atomic::write(path, content)
}

fn update(change: impl FnOnce(&mut Document)) -> io::Result<Option<PathBuf>> {
    let path = env_file_path()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no workspace is open"))?;
    format::guard(&path, "environment file")?;
    let loaded = atomic::load_or_preserve(&path, Document::parse)?;
    let mut document = loaded.value.unwrap_or_else(Document::starter);
    change(&mut document);
    let result = write_document(&path, &document);
    invalidate();
    result.map(|()| loaded.preserved)
}

pub fn read_environments() -> String {
    serde_json::to_string_pretty(&read_document().environments).unwrap_or_else(|_| "[]".into())
}

pub fn add(name: &str) -> io::Result<Option<PathBuf>> {
    update(|document| {
        document.find_or_add(name);
    })
}

pub fn set_variables(name: &str, variables: Vec<KeyValue>) -> io::Result<Option<PathBuf>> {
    update(|document| document.find_or_add(name).variables = variables)
}

pub fn read_active() -> String {
    if let Ok(guard) = active_cache().read() {
        if let Some(name) = guard.as_ref() {
            return name.clone();
        }
    }
    let name = read_document().active_environment;
    if let Ok(mut guard) = active_cache().write() {
        *guard = Some(name.clone());
    }
    name
}

pub fn save_active(name: &str) -> io::Result<Option<PathBuf>> {
    update(|document| document.active_environment = name.to_string())
}

pub fn delete(name: &str) -> io::Result<Option<PathBuf>> {
    update(|document| {
        document.environments.retain(|env| env.name != name);
        if document.active_environment == name {
            document.active_environment = document
                .environments
                .first()
                .map(|env| env.name.clone())
                .unwrap_or_default();
        }
    })
}

pub fn rename(old_name: &str, new_name: &str) -> io::Result<Option<PathBuf>> {
    update(|document| {
        if let Some(env) = document
            .environments
            .iter_mut()
            .find(|env| env.name == old_name)
        {
            env.name = new_name.to_string();
        }
        if document.active_environment == old_name {
            document.active_environment = new_name.to_string();
        }
    })
}

pub fn init_workspace(path: &str) -> io::Result<()> {
    if path.is_empty() {
        return Ok(());
    }
    let env_path = PathBuf::from(path).join(".arc").join("environments.json");
    if !env_path.exists() {
        write_document(&env_path, &Document::starter())?;
    }
    invalidate();
    Ok(())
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
    let document = read_document();
    document
        .environments
        .into_iter()
        .find(|env| env.name == document.active_environment)
        .map(|env| {
            env.variables
                .into_iter()
                .filter(|variable| variable.active)
                .map(|variable| (variable.key, variable.value))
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
