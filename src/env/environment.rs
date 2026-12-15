use crate::fs::request::KeyValue;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Environment {
    pub name: String,
    #[serde(default)]
    pub variables: Vec<KeyValue>,
}

impl Environment {
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_string(),
            variables: Vec::new(),
        }
    }
}
