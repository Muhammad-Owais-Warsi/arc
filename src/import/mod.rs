pub mod flow;
pub mod openapi;
pub mod postman;
pub mod write;

use std::path::Path;

use postman::{Imported, joined_names, left_out};
use write::{Written, unique_name, write_collection};

use crate::env::Environment;
use crate::fs;

const NOT_OPENAPI_YAML: &str = "This YAML file isn't an OpenAPI or Swagger file.";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Postman,
    OpenApi,
}

impl Format {
    pub fn limits(self) -> &'static str {
        match self {
            Format::Postman => "https://muhammad-owais-warsi.github.io/arc/docs/postman.html#not-supported-yet",
            Format::OpenApi => "https://muhammad-owais-warsi.github.io/arc/docs/openapi.html#not-supported-yet",
        }
    }
}

pub enum Outcome {
    Collection {
        format: Format,
        written: Written,
        environment: Option<String>,
    },
    Environment {
        name: String,
        variables: usize,
    },
}

pub fn import_file(file: &Path, workspace: &Path) -> Result<Outcome, String> {
    let text = std::fs::read_to_string(file)
        .map_err(|err| format!("Arc couldn't read {}: {err}", file.display()))?;
    let yaml = file
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"));
    let text = text.trim_start_matches('\u{feff}');
    let parsed = match yaml {
        true => serde_yaml_ng::from_str::<serde_json::Value>(text)
            .map_err(|err| format!("Arc couldn't read this YAML file: {err}")),
        false => serde_json::from_str::<serde_json::Value>(text).map_err(|err| err.to_string()),
    };
    if yaml && !parsed.as_ref().is_ok_and(openapi::is_openapi) {
        return Err(parsed.err().unwrap_or_else(|| NOT_OPENAPI_YAML.into()));
    }
    let (imported, format) = match parsed {
        Ok(spec) if openapi::is_openapi(&spec) => {
            (Imported::Collection(openapi::parse(&spec)?), Format::OpenApi)
        }
        _ => (postman::parse(text)?, Format::Postman),
    };
    match imported {
        Imported::Collection(collection) => {
            let written = write_collection(&collection, workspace)
                .map_err(|err| format!("Arc couldn't write the requests: {err}"))?;
            let environment = (!collection.variables.is_empty())
                .then(|| add_environment(&collection.name, collection.variables))
                .transpose()?;
            Ok(Outcome::Collection {
                format,
                written,
                environment,
            })
        }
        Imported::Environment(environment) => {
            let variables = environment.variables.len();
            let name = add_environment(&environment.name, environment.variables)?;
            Ok(Outcome::Environment { name, variables })
        }
    }
}

fn add_environment(name: &str, variables: Vec<fs::request::KeyValue>) -> Result<String, String> {
    let existing: Vec<Environment> =
        serde_json::from_str(&fs::env::read_environments()).unwrap_or_default();
    let name = unique_name(name, |candidate| existing.iter().any(|env| env.name == candidate));
    fs::env::set_variables(&name, variables)
        .map_err(|err| format!("Arc couldn't save the environment: {err}"))?;
    Ok(name)
}

impl Outcome {
    pub fn title(&self) -> String {
        match self {
            Outcome::Collection { written, .. } => format!("Imported “{}”", folder_name(written)),
            Outcome::Environment { name, .. } => format!("Imported the environment “{name}”"),
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Outcome::Collection {
                written,
                environment,
                ..
            } => {
                let mut summary = counts(written);
                if let Some(environment) = environment {
                    summary.push_str(&format!(" Variables are in the “{environment}” environment."));
                }
                let skipped = left_out(&written.notes);
                if skipped.is_empty() {
                    return summary;
                }
                let skipped: Vec<&str> = skipped.iter().map(String::as_str).collect();
                format!("{summary}\n\nLeft out {}.", joined_names(&skipped))
            }
            Outcome::Environment { variables, .. } => counted(*variables, "variable"),
        }
    }

    pub fn left_out_of(&self) -> Option<Format> {
        match self {
            Outcome::Collection { format, written, .. } if !written.notes.is_empty() => Some(*format),
            _ => None,
        }
    }

    pub fn for_agent(&self) -> String {
        let mut report = serde_json::json!({ "imported": self.title() });
        match self {
            Outcome::Collection {
                written,
                environment,
                ..
            } => {
                report["folder"] = folder_name(written).into();
                report["requests"] = written.requests.into();
                report["folders"] = written.folders.into();
                report["environment"] = environment.clone().into();
                report["left_out"] = written
                    .notes
                    .iter()
                    .map(|note| format!("{}: {}", note.at, note.what))
                    .collect::<Vec<_>>()
                    .into();
            }
            Outcome::Environment { name, variables } => {
                report["environment"] = name.clone().into();
                report["variables"] = (*variables).into();
            }
        }
        report.to_string()
    }
}

fn folder_name(written: &Written) -> String {
    written
        .folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn counts(written: &Written) -> String {
    let requests = counted(written.requests, "request");
    match written.folders {
        0 => format!("{requests}."),
        folders => format!("{requests} in {}.", counted(folders, "folder")),
    }
}

fn counted(count: usize, thing: &str) -> String {
    match count {
        1 => format!("1 {thing}"),
        count => format!("{count} {thing}s"),
    }
}
