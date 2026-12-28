pub mod bruno;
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
const NOT_A_COLLECTION: &str = "This folder isn't a Bruno collection. Arc looks for a bruno.json or opencollection.yml file in it.";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Postman,
    OpenApi,
    Bruno,
}

impl Format {
    pub fn limits(self) -> &'static str {
        match self {
            Format::Postman => "https://muhammad-owais-warsi.github.io/arc/docs/postman.html#not-supported-yet",
            Format::OpenApi => "https://muhammad-owais-warsi.github.io/arc/docs/openapi.html#not-supported-yet",
            Format::Bruno => "https://muhammad-owais-warsi.github.io/arc/docs/bruno.html#not-supported-yet",
        }
    }
}

pub enum Outcome {
    Collection {
        format: Format,
        written: Written,
        environments: Vec<String>,
    },
    Environment {
        name: String,
        variables: usize,
    },
}

pub fn import_file(file: &Path, workspace: &Path) -> Result<Outcome, String> {
    let (imported, format) = parse(file)?;
    match imported {
        Imported::Collection(collection) => {
            let written = write_collection(&collection, workspace)
                .map_err(|err| format!("Arc couldn't write the requests: {err}"))?;
            let mut environments = Vec::new();
            for environment in collection.environments {
                fs::env::add(&environment.name)
                    .map_err(|err| format!("Arc couldn't save the environment: {err}"))?;
                environments.push(environment.name);
            }
            Ok(Outcome::Collection {
                format,
                written,
                environments,
            })
        }
        Imported::Environment(environment) if fs::env::is_all(&environment.name) => {
            let variables = environment.variables.len();
            add_shared(environment.variables)?;
            Ok(Outcome::Environment {
                name: environment.name,
                variables,
            })
        }
        Imported::Environment(environment) => {
            let variables = environment.variables.len();
            let name = add_environment(&environment.name, environment.variables)?;
            Ok(Outcome::Environment { name, variables })
        }
    }
}

fn parse(file: &Path) -> Result<(Imported, Format), String> {
    if let Some(bruno) = bruno::read(file) {
        return bruno.map(|imported| (imported, Format::Bruno));
    }
    if file.is_dir() {
        return Err(NOT_A_COLLECTION.into());
    }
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
    match parsed {
        Ok(spec) if openapi::is_openapi(&spec) => Ok((Imported::Collection(openapi::parse(&spec)?), Format::OpenApi)),
        _ => Ok((postman::parse(text)?, Format::Postman)),
    }
}

fn add_shared(variables: Vec<fs::variable::Variable>) -> Result<(), String> {
    let mut rows = fs::env::read_shared();
    for variable in variables {
        let row = fs::request::KeyValue {
            key: variable.key,
            value: variable.value,
            active: variable.active,
        };
        match rows.iter_mut().find(|kept| kept.key == row.key) {
            Some(kept) => *kept = row,
            None => rows.push(row),
        }
    }
    fs::env::set_variables(fs::variable::ALL_ENVIRONMENTS, rows)
        .map(|_| ())
        .map_err(|err| format!("Arc couldn't save the workspace variables: {err}"))
}

fn add_environment(name: &str, variables: Vec<fs::variable::Variable>) -> Result<String, String> {
    let existing: Vec<Environment> =
        serde_json::from_str(&fs::env::read_environments()).unwrap_or_default();
    let name = unique_name(name, |candidate| existing.iter().any(|env| env.name == candidate));
    let variables = variables
        .into_iter()
        .map(|variable| fs::request::KeyValue {
            key: variable.key,
            value: variable.value,
            active: variable.active,
        })
        .collect();
    fs::env::set_variables(&name, variables)
        .map_err(|err| format!("Arc couldn't save the environment: {err}"))?;
    Ok(name)
}

impl Outcome {
    pub fn title(&self) -> String {
        match self {
            Outcome::Collection { written, .. } => format!("Imported “{}”", folder_name(written)),
            Outcome::Environment { name, .. } if fs::env::is_all(name) => "Imported the workspace variables".to_string(),
            Outcome::Environment { name, .. } => format!("Imported the environment “{name}”"),
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Outcome::Collection {
                written,
                environments,
                ..
            } => {
                let mut summary = counts(written);
                match environments.as_slice() {
                    [] => {}
                    [only] => summary.push_str(&format!(" Variables are in the “{only}” environment.")),
                    many => {
                        let quoted: Vec<String> = many.iter().map(|name| format!("“{name}”")).collect();
                        let quoted: Vec<&str> = quoted.iter().map(String::as_str).collect();
                        summary.push_str(&format!(" Added the {} environments.", joined_names(&quoted)));
                    }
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
                environments,
                ..
            } => {
                report["folder"] = folder_name(written).into();
                report["requests"] = written.requests.into();
                report["folders"] = written.folders.into();
                report["environments"] = environments.clone().into();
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
