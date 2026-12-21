pub mod flow;
pub mod postman;
pub mod write;

use std::path::Path;

use postman::{Imported, left_out};
use write::{Written, unique_name, write_collection};

use crate::env::Environment;
use crate::fs;

pub enum Outcome {
    Collection {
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
    match postman::parse(&text)? {
        Imported::Collection(collection) => {
            let written = write_collection(&collection, workspace)
                .map_err(|err| format!("Arc couldn't write the requests: {err}"))?;
            let environment = (!collection.variables.is_empty())
                .then(|| add_environment(&collection.name, collection.variables))
                .transpose()?;
            Ok(Outcome::Collection {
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
            } => {
                let mut summary = counts(written);
                if let Some(environment) = environment {
                    summary.push_str(&format!(" Variables are in the “{environment}” environment."));
                }
                let skipped = left_out(&written.notes);
                if skipped.is_empty() {
                    return summary;
                }
                let bullets: Vec<String> = skipped.iter().map(|line| format!("•  {line}")).collect();
                format!("{summary}\n\nArc can't hold these yet, so they were left out:\n{}", bullets.join("\n"))
            }
            Outcome::Environment { variables, .. } => counted(*variables, "variable"),
        }
    }

    pub fn left_anything_out(&self) -> bool {
        matches!(self, Outcome::Collection { written, .. } if !written.notes.is_empty())
    }

    pub fn for_agent(&self) -> String {
        let mut report = serde_json::json!({ "imported": self.title() });
        match self {
            Outcome::Collection {
                written,
                environment,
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
