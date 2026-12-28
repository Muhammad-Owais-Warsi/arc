use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use serde::{Deserialize, Serialize};

use super::atomic;
use super::format;
use super::request::KeyValue;
use super::variable::{ALL_ENVIRONMENTS, Variable};
use crate::env::Environment;

#[derive(Default, Serialize, Deserialize)]
struct Document {
    #[serde(default)]
    active_environment: String,
    #[serde(default)]
    environments: Vec<Environment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    variables: Vec<KeyValue>,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

impl Document {
    fn starter() -> Self {
        Self {
            active_environment: "local".into(),
            environments: ["local", "production"].map(Environment::named).into(),
            variables: Vec::new(),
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
    if is_all(name) {
        return update(|document| document.variables = variables);
    }
    update(|document| document.find_or_add(name).variables = variables)
}

pub fn set_workspace_variables(variables: &[Variable]) -> io::Result<Option<PathBuf>> {
    update(|document| {
        document.variables = rows_tagged(variables, "");
        for env in document.environments.iter_mut() {
            env.variables = rows_tagged(variables, &env.name);
        }
    })
}

fn rows_tagged(variables: &[Variable], environment: &str) -> Vec<KeyValue> {
    variables
        .iter()
        .filter(|variable| variable.environment == environment)
        .map(|variable| KeyValue {
            key: variable.key.clone(),
            value: variable.value.clone(),
            active: variable.active,
        })
        .collect()
}

pub fn is_all(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(ALL_ENVIRONMENTS)
}

pub fn read_shared() -> Vec<KeyValue> {
    read_document().variables
}

pub fn read_rows(name: &str) -> Vec<KeyValue> {
    if is_all(name) {
        return read_shared();
    }
    read_document()
        .environments
        .into_iter()
        .find(|env| env.name == name)
        .map(|env| env.variables)
        .unwrap_or_default()
}

pub fn names() -> Vec<String> {
    read_document().environments.into_iter().map(|env| env.name).collect()
}

pub fn workspace_variables() -> Vec<Variable> {
    let document = read_document();
    let shared = document.variables.into_iter().map(|row| row_of(row, ""));
    let tagged = document
        .environments
        .into_iter()
        .flat_map(|env| {
            let name = env.name;
            env.variables.into_iter().map(move |row| row_of(row, &name))
        });
    shared.chain(tagged).collect()
}

fn row_of(row: KeyValue, environment: &str) -> Variable {
    Variable {
        key: row.key,
        value: row.value,
        active: row.active,
        environment: environment.to_string(),
        secret: false,
    }
}

pub fn clone(from: &str, to: &str) -> io::Result<Option<PathBuf>> {
    let source = read_document()
        .environments
        .into_iter()
        .find(|env| env.name == from)
        .map(|env| env.variables)
        .unwrap_or_default();
    update(|document| document.find_or_add(to).variables = source)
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
            document.active_environment.clear();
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

static ACTIVE_CACHE: OnceLock<RwLock<Option<String>>> = OnceLock::new();

fn active_cache() -> &'static RwLock<Option<String>> {
    ACTIVE_CACHE.get_or_init(|| RwLock::new(None))
}

pub fn invalidate() {
    if let Ok(mut guard) = active_cache().write() {
        *guard = None;
    }
    super::variable::changed();
}


pub fn all_variable_spans(text: &str) -> Vec<(usize, usize, String)> {
    super::scope::spans(text)
}
