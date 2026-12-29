use std::{
    fs::{OpenOptions, create_dir, read_to_string, remove_dir_all, remove_file},
    io::{self, Write},
    path::Path,
    time::Duration,
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::variable::Variable;
use super::{atomic, format};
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HttpVersion {
    #[default]
    Auto,
    Http1,
    Http2,
}

impl HttpVersion {
    pub const ALL: [HttpVersion; 3] = [HttpVersion::Auto, HttpVersion::Http1, HttpVersion::Http2];

    pub fn label(self) -> &'static str {
        match self {
            HttpVersion::Auto => "Auto",
            HttpVersion::Http1 => "HTTP/1.1",
            HttpVersion::Http2 => "HTTP/2",
        }
    }
}

pub const USUAL_REDIRECT_LIMIT: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct RequestSettings {
    pub timeout_ms: u64,
    pub http_version: HttpVersion,
    pub verify_ssl: bool,
    pub follow_redirects: bool,
    pub max_redirects: u32,
    pub send_referer: bool,
    pub send_cookies: bool,
    pub save_cookies: bool,
}

impl Default for RequestSettings {
    fn default() -> Self {
        Self {
            timeout_ms: 0,
            http_version: HttpVersion::Auto,
            verify_ssl: true,
            follow_redirects: true,
            max_redirects: USUAL_REDIRECT_LIMIT,
            send_referer: true,
            send_cookies: true,
            save_cookies: true,
        }
    }
}

impl RequestSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn connection(&self) -> Self {
        Self {
            timeout_ms: 0,
            ..*self
        }
    }

    pub fn timeout(&self) -> Option<Duration> {
        (self.timeout_ms > 0).then(|| Duration::from_millis(self.timeout_ms))
    }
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
    #[serde(default, skip_serializing_if = "RequestSettings::is_default")]
    pub settings: RequestSettings,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<Variable>,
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
    let value = serde_json::from_str(&content)?;
    let mut value = format::upgrade(value, format::UPGRADES);
    fill_secrets(path, &mut value);
    Ok(value)
}

fn fill_secrets(path: &Path, value: &mut serde_json::Value) {
    let Some(rows) = value.get_mut("variables") else {
        return;
    };
    let Ok(mut variables) = serde_json::from_value::<Vec<Variable>>(rows.clone()) else {
        return;
    };
    if variables.iter().any(|variable| variable.secret) {
        super::secrets::fill(path, &mut variables);
        if let Ok(filled) = serde_json::to_value(variables) {
            *rows = filled;
        }
    }
}

fn kept(path: &Path, content: &RequestFileContent) -> RequestFileContent {
    super::variable::changed();
    RequestFileContent {
        variables: super::secrets::keep(path, &content.variables),
        ..content.clone()
    }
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
    format::guard(path, "request")?;
    atomic::write(path, encode(&kept(path, content))?)
}

pub fn create(path: &Path, content: &RequestFileContent) -> io::Result<()> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(&encode(&kept(path, content))?)
}

fn encode(content: &RequestFileContent) -> io::Result<Vec<u8>> {
    let value = serde_json::to_value(content).map_err(io::Error::other)?;
    serde_json::to_vec_pretty(&format::stamp(value)).map_err(io::Error::other)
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
    super::secrets::moved(Path::new(old_path), Path::new(new_path));
    super::history::moved(Path::new(old_path), Path::new(new_path));
    super::variable::changed();
    Ok(new_path.to_string())
}

pub fn file(name: &str, parent_dir: &str) -> io::Result<String> {
    let path = format!("{parent_dir}/{name}.json");

    let mut file = OpenOptions::new()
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
        auth: Credentials::Inherit,
        body: Body {
            body_type: "JSON".to_string(),
            body: String::new(),
            form: vec![],
        },
        settings: RequestSettings::default(),
        variables: vec![],
    };

    file.write_all(&encode(&content)?)?;

    Ok(path)
}

pub fn folder(name: &str, parent_dir: &str) -> io::Result<String> {
    let path = format!("{parent_dir}/{name}");
    create_dir(&path)?;
    Ok(path)
}