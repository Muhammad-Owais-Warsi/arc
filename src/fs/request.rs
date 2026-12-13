use std::{
    fs::{OpenOptions, create_dir_all, read_to_string, remove_dir_all, remove_file},
    io::{self},
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::auth::AuthType;

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub active: bool,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Clone)]
pub struct Auth {
    pub auth_type: AuthType,
    pub username: String,
    pub password: String,
    pub token: String,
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
    pub auth: Auth,
    pub body: Body,
}

pub fn read(path: &Path) -> serde_json::Value {
    let Ok(content) = read_to_string(path) else {
        return serde_json::json!({});
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) else {
        return serde_json::json!({});
    };
    value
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
    let file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .create(true)
        .open(path)?;
    serde_json::to_writer_pretty(file, content).map_err(io::Error::other)?;
    Ok(())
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
        auth: Auth {
            auth_type: AuthType::None,
            username: String::new(),
            password: String::new(),
            token: String::new(),
        },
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
    create_dir_all(&path)?;
    Ok(path)
}