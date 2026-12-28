use std::io;
use std::path::{Path, PathBuf};

use super::postman::{Collection, Node, Note};
use crate::fs::folder::{self, FolderFile};
use crate::fs::request;
use crate::fs::variable::Variable;

const FORBIDDEN: &str = "<>:\"/\\|?*";
const LONGEST: usize = 100;
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

#[derive(Debug, Default)]
pub struct Written {
    pub folder: PathBuf,
    pub folders: usize,
    pub requests: usize,
    pub notes: Vec<Note>,
}

pub fn write_collection(collection: &Collection, into: &Path) -> io::Result<Written> {
    let folder = unused(into, &safe_name(&collection.name), "")?;
    let staging = into.join(format!(".{}.importing-{}", stem(&folder), std::process::id()));
    let mut written = Written {
        folder: folder.clone(),
        notes: collection.notes.clone(),
        ..Written::default()
    };
    let result = stage(collection, &staging, &mut written).and_then(|()| std::fs::rename(&staging, &folder));
    if result.is_ok() {
        crate::fs::secrets::moved(&staging, &folder);
    }
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result.map(|()| written)
}

fn stage(collection: &Collection, staging: &Path, written: &mut Written) -> io::Result<()> {
    std::fs::create_dir(staging)?;
    let own = collection_variables(collection);
    let moved = moved_up(&own, &collection.children);
    folder::create(
        staging,
        &FolderFile {
            auth: collection.auth.clone(),
            variables: [own, moved.clone()].concat(),
        },
    )?;
    write_nodes(&collection.children, staging, &moved, written)
}

pub fn moved_up(own: &[Variable], children: &[Node]) -> Vec<Variable> {
    let mut moved: Vec<Variable> = Vec::new();
    let requests = children.iter().filter_map(|child| match child {
        Node::Request(content) => Some(content),
        Node::Folder { .. } => None,
    });
    for variable in requests.flat_map(|content| &content.variables) {
        if !own.iter().chain(&moved).any(|taken| taken.key == variable.key) {
            moved.push(variable.clone());
        }
    }
    moved
}

fn collection_variables(collection: &Collection) -> Vec<Variable> {
    let shared = collection.variables.iter().cloned().map(|variable| variable.tagged(""));
    let tagged = collection.environments.iter().flat_map(|environment| {
        environment
            .variables
            .iter()
            .cloned()
            .map(|variable| variable.tagged(&environment.name))
    });
    shared.chain(tagged).collect()
}

fn write_nodes(nodes: &[Node], into: &Path, moved: &[Variable], written: &mut Written) -> io::Result<()> {
    for node in nodes {
        match node {
            Node::Folder {
                name,
                auth,
                variables,
                children,
            } => {
                let folder = unused(into, &safe_name(name), "")?;
                std::fs::create_dir(&folder)?;
                let lifted = moved_up(variables, children);
                folder::create(
                    &folder,
                    &FolderFile {
                        auth: auth.clone(),
                        variables: [variables.clone(), lifted.clone()].concat(),
                    },
                )?;
                written.folders += 1;
                write_nodes(children, &folder, &lifted, written)?;
            }
            Node::Request(content) => {
                let path = unused(into, &safe_name(&content.name), ".json")?;
                let mut content = content.clone();
                content.name = stem(&path);
                content.variables.retain(|variable| !moved.contains(variable));
                request::create(&path, &content)?;
                written.requests += 1;
            }
        }
    }
    Ok(())
}

pub fn safe_name(name: &str) -> String {
    let replaced: String = name
        .trim()
        .chars()
        .map(|c| if c.is_control() || FORBIDDEN.contains(c) { '-' } else { c })
        .take(LONGEST)
        .collect();
    let trimmed = replaced.trim().trim_matches('.').trim().to_string();
    if trimmed.is_empty() {
        return "Untitled".into();
    }
    let stem = trimmed.split('.').next().unwrap_or_default().trim().to_uppercase();
    let reserved = RESERVED.contains(&stem.as_str())
        || ["COM", "LPT"].iter().any(|device| {
            stem.strip_prefix(device)
                .is_some_and(|rest| rest.len() == 1 && rest.chars().all(|c| c.is_ascii_digit()))
        });
    if reserved { format!("{trimmed} request") } else { trimmed }
}

pub fn unique_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    (2..)
        .map(|n| format!("{name} ({n})"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_string())
}

fn unused(into: &Path, name: &str, extension: &str) -> io::Result<PathBuf> {
    let taken = |candidate: &str| {
        let path = into.join(format!("{candidate}{extension}"));
        path.exists() || (extension.is_empty() && into.join(format!("{candidate}.json")).exists())
    };
    let name = unique_name(name, taken);
    Ok(into.join(format!("{name}{extension}")))
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}
