use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn changed() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

pub const ALL_ENVIRONMENTS: &str = "All";

const SECRET_WORDS: &[&str] = &["token", "secret", "password", "passwd", "apikey", "api_key", "api-key"];

pub fn looks_secret(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    SECRET_WORDS.iter().any(|word| name.contains(word))
}

pub fn mark_new_secrets(saved: &[Variable], variables: &mut [Variable]) {
    for variable in variables.iter_mut() {
        let known = saved.iter().any(|old| old.key.trim() == variable.key.trim());
        if !known && looks_secret(&variable.key) {
            variable.secret = true;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variable {
    pub key: String,
    #[serde(default)]
    pub value: String,
    #[serde(default = "enabled")]
    pub active: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub environment: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub secret: bool,
}

fn enabled() -> bool {
    true
}

fn is_false(value: &bool) -> bool {
    !value
}

impl Variable {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            active: true,
            ..Self::default()
        }
    }

    pub fn tagged(mut self, environment: &str) -> Self {
        self.environment = tag(environment);
        self
    }

    pub fn hidden(mut self) -> Self {
        self.secret = true;
        self
    }

    pub fn for_every_environment(&self) -> bool {
        self.environment.is_empty()
    }

    pub fn environment_label(&self) -> &str {
        if self.for_every_environment() {
            ALL_ENVIRONMENTS
        } else {
            &self.environment
        }
    }
}

pub fn tag(environment: &str) -> String {
    match environment.trim() {
        ALL_ENVIRONMENTS => String::new(),
        name => name.to_string(),
    }
}

pub fn grouped(variables: &[Variable]) -> Vec<Vec<Variable>> {
    let mut groups: Vec<Vec<Variable>> = Vec::new();
    for variable in variables {
        let home = groups.iter_mut().find(|group| {
            !variable.key.is_empty()
                && group[0].key == variable.key
                && group.iter().all(|kept| kept.environment != variable.environment)
        });
        match home {
            Some(group) => group.push(variable.clone()),
            None => groups.push(vec![variable.clone()]),
        }
    }
    groups
}

pub fn flattened(variables: &[Variable]) -> Vec<Variable> {
    grouped(variables).into_iter().flatten().collect()
}
