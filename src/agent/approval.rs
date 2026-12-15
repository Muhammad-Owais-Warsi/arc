use std::collections::HashSet;

use url::Url;

#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    pub method: String,
    pub host: String,
    pub known_hosts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Concern {
    ChangesData { method: String, host: String },
    NewHost(String),
}

impl Concern {
    pub fn reason(&self) -> String {
        match self {
            Self::ChangesData { method, .. } => format!("{method} can change data"),
            Self::NewHost(host) => format!("This request was not saved with {host}"),
        }
    }
}

pub fn concerns(outgoing: &Outgoing, allowed: &HashSet<Concern>) -> Vec<Concern> {
    let mut found = Vec::new();
    if !matches!(outgoing.method.as_str(), "GET" | "HEAD" | "OPTIONS") {
        found.push(Concern::ChangesData {
            method: outgoing.method.clone(),
            host: outgoing.host.clone(),
        });
    }
    if !outgoing.known_hosts.contains(&outgoing.host) {
        found.push(Concern::NewHost(outgoing.host.clone()));
    }
    found.retain(|concern| !allowed.contains(concern));
    found
}

pub fn host_of(url: &str) -> Option<String> {
    let url = Url::parse(url.trim()).ok()?;
    let host = url.host_str()?;
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    })
}

pub fn host_from_variable(url: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    let url = url.trim();
    let address = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let (name, _) = address.strip_prefix("{{")?.split_once("}}")?;
    let value = lookup(name.trim())?;
    if value.contains("://") {
        host_of(&value)
    } else {
        host_of(&format!("https://{value}"))
    }
}
