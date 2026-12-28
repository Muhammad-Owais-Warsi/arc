use std::collections::HashMap;

use super::variable::Variable;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Request,
    Folder(String),
    Workspace,
}

impl Place {
    pub fn label(&self) -> &str {
        match self {
            Place::Request => "This request",
            Place::Folder(name) => name,
            Place::Workspace => "Workspace",
        }
    }
}

pub struct Layer {
    pub place: Place,
    pub variables: Vec<Variable>,
}

impl Layer {
    pub fn new(place: Place, variables: Vec<Variable>) -> Self {
        Self { place, variables }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub value: String,
    pub place: Place,
    pub environment: String,
    pub secret: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Scope {
    found: HashMap<String, Found>,
}

impl Scope {
    pub fn resolve(layers: Vec<Layer>, environment: &str) -> Self {
        let mut found = HashMap::new();
        for layer in layers {
            let usable = |variable: &&Variable| variable.active && !variable.key.trim().is_empty();
            let tagged = layer
                .variables
                .iter()
                .filter(usable)
                .filter(|variable| !environment.is_empty() && variable.environment == environment);
            let untagged = layer
                .variables
                .iter()
                .filter(usable)
                .filter(|variable| variable.for_every_environment());
            for variable in tagged.chain(untagged) {
                found.entry(variable.key.trim().to_string()).or_insert_with(|| Found {
                    value: variable.value.clone(),
                    place: layer.place.clone(),
                    environment: variable.environment.clone(),
                    secret: variable.secret,
                });
            }
        }
        Self { found }
    }

    pub fn get(&self, name: &str) -> Option<&Found> {
        self.found.get(name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.found.get(name).map(|found| found.value.as_str())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.found.contains_key(name)
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.found.keys().cloned().collect();
        names.sort();
        names
    }

    pub fn values(&self) -> HashMap<String, String> {
        self.found
            .iter()
            .map(|(name, found)| (name.clone(), found.value.clone()))
            .collect()
    }

    pub fn interpolate(&self, input: &str) -> String {
        if self.found.is_empty() || !input.contains("{{") {
            return input.to_string();
        }
        let mut out = String::with_capacity(input.len());
        let mut last = 0;
        for (start, end, name) in spans(input) {
            if let Some(value) = self.value(&name) {
                out.push_str(&input[last..start]);
                out.push_str(value);
                last = end;
            }
        }
        out.push_str(&input[last..]);
        out
    }
}

pub fn spans(text: &str) -> Vec<(usize, usize, String)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'{' && bytes[i + 1] == b'{' {
            match closing(bytes, i + 2) {
                Some(end) => {
                    let name = text[i + 2..end - 2].trim().to_string();
                    if !name.is_empty() && !name.chars().any(char::is_control) {
                        out.push((i, end, name));
                    }
                    i = end;
                }
                None => i += 2,
            }
            continue;
        }
        i += text[i..].chars().next().map(char::len_utf8).unwrap_or(1);
    }
    out
}

fn closing(bytes: &[u8], from: usize) -> Option<usize> {
    let mut j = from;
    while j + 1 < bytes.len() {
        match bytes[j] {
            b'\n' | b'\r' => return None,
            b'}' if bytes[j + 1] == b'}' => return Some(j + 2),
            _ => j += 1,
        }
    }
    None
}
