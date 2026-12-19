use std::{
    fs::{OpenOptions, create_dir, read_to_string, remove_dir_all, remove_file},
    io::{self},
    path::Path,
};

use serde::{Deserialize, Serialize};

use super::atomic;
use crate::auth::Credentials;

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct FormField {
    pub key: String,
    pub value: String,
    pub active: bool,
    #[serde(default)]
    pub file: bool,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Clone)]
pub struct Body {
    pub body_type: String,
    pub body: String,
    #[serde(default)]
    pub form: Vec<FormField>,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Clone)]
pub struct RequestFileContent {
    pub name: String,
    pub url: String,
    pub method: String,
    pub params: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    #[serde(default)]
    pub auth: Credentials,
    pub body: Body,
}

pub fn load(path: &Path) -> RequestFileContent {
    read(path)
        .ok()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

pub fn read(path: &Path) -> io::Result<serde_json::Value> {
    let content = read_to_string(path)?;
    if content.trim().is_empty() {
        return Ok(serde_json::json!({}));
    }
    Ok(serde_json::from_str(&content)?)
}

#[derive(Deserialize)]
struct MethodOnly {
    #[serde(default)]
    method: String,
}

pub fn read_method(path: &Path) -> String {
    let Ok(file) = std::fs::File::open(path) else {
        return String::new();
    };
    serde_json::from_reader::<_, MethodOnly>(std::io::BufReader::new(file))
        .map(|parsed| parsed.method.to_uppercase())
        .unwrap_or_default()
}

pub fn write(path: &Path, content: &RequestFileContent) -> io::Result<()> {
    let content = serde_json::to_vec_pretty(content).map_err(io::Error::other)?;
    atomic::write(path, content)
}

pub fn delete(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        remove_dir_all(path)?;
    } else {
        remove_file(path)?;
    }
    Ok(())
}

pub fn trash(path: &Path) -> io::Result<()> {
    trash::delete(path).map_err(io::Error::other)
}

pub fn rename(old_path: &str, new_path: &str) -> io::Result<String> {
    std::fs::rename(old_path, new_path)?;
    Ok(new_path.to_string())
}

pub fn file(name: &str, parent_dir: &str) -> io::Result<String> {
    let path = format!("{parent_dir}/{name}.json");

    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;

    let default_headers = vec![
        KeyValue {
            key: "Content-Type".to_string(),
            value: "application/json".to_string(),
            active: false,
        },
        KeyValue {
            key: "Content-Type".to_string(),
            value: "text/html".to_string(),
            active: false,
        },
        KeyValue {
            key: "Content-Type".to_string(),
            value: "text/plain".to_string(),
            active: false,
        },
    ];

    let content = RequestFileContent {
        name: name.to_string(),
        url: String::new(),
        method: "GET".to_string(),
        params: vec![],
        headers: default_headers,
        auth: Credentials::None,
        body: Body {
            body_type: "JSON".to_string(),
            body: String::new(),
            form: vec![],
        },
    };

    serde_json::to_writer_pretty(file, &content).map_err(io::Error::other)?;

    Ok(path)
}

pub fn folder(name: &str, parent_dir: &str) -> io::Result<String> {
    let path = format!("{parent_dir}/{name}");
    create_dir(&path)?;
    Ok(path)
}