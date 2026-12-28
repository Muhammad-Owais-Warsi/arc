pub mod bru;
pub mod export;
pub mod lang;
pub mod open;
pub mod request;

use std::path::{Path, PathBuf};

use serde_json::Value;

use request::{Level, as_variables, inherit_headers, note};
use crate::auth::Credentials;
use crate::fs::request::{KeyValue, RequestFileContent};
use crate::import::postman::{Collection, Environment, Imported, Node, Note, Skipped};

const BRU_CONFIG: &str = "bruno.json";
const YAML_CONFIG: &str = "opencollection.yml";
const ENVIRONMENTS: &str = "environments";
const IGNORED: [&str; 1] = ["node_modules"];
const STRAY_BRU: &str = "This .bru file isn't inside a Bruno collection. Pick the collection's bruno.json file instead.";
const STRAY_YAML: &str =
    "This file isn't inside a Bruno collection. Pick the collection's opencollection.yml file instead.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Bru,
    Yaml,
}

enum Source {
    Folder(PathBuf, Style),
    Export(Value),
    Bundled(Value),
    Environment(Value),
    Stray(&'static str),
}

pub fn read(path: &Path) -> Option<Result<Imported, String>> {
    let imported = match source(path)? {
        Source::Folder(root, style) => folder_collection(&root, style),
        Source::Export(value) => exported(&value),
        Source::Bundled(value) => bundled(&value),
        Source::Environment(value) => Imported::Environment(export::environment(&value, &mut Vec::new())),
        Source::Stray(reason) => return Some(Err(reason.into())),
    };
    Some(Ok(imported))
}

fn source(path: &Path) -> Option<Source> {
    if path.is_dir() {
        return style_of(path).map(|style| Source::Folder(path.to_path_buf(), style));
    }
    let file_name = path.file_name()?.to_string_lossy().to_lowercase();
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    match extension.as_str() {
        "bru" => Some(match root_above(path) {
            Some((root, style)) => Source::Folder(root, style),
            None => Source::Stray(STRAY_BRU),
        }),
        "json" => {
            let value = json(path)?;
            if export::is_export(&value) {
                Some(Source::Export(value))
            } else if export::is_environment(&value) {
                Some(Source::Environment(value))
            } else if file_name == BRU_CONFIG {
                Some(Source::Folder(path.parent()?.to_path_buf(), Style::Bru))
            } else {
                None
            }
        }
        "yml" | "yaml" => {
            let value = yaml(path).ok()?;
            if value.get("opencollection").is_some() {
                let bundled = value.get("bundled").and_then(Value::as_bool) == Some(true)
                    || value.get("items").is_some_and(Value::is_array);
                return Some(match bundled {
                    true => Source::Bundled(value),
                    false => Source::Folder(path.parent()?.to_path_buf(), Style::Yaml),
                });
            }
            if !matches!(open::kind(&value), "http" | "graphql" | "grpc" | "websocket" | "folder") {
                return None;
            }
            Some(match root_above(path) {
                Some((root, Style::Yaml)) => Source::Folder(root, Style::Yaml),
                _ => Source::Stray(STRAY_YAML),
            })
        }
        _ => None,
    }
}

fn style_of(folder: &Path) -> Option<Style> {
    if folder.join(BRU_CONFIG).is_file() {
        Some(Style::Bru)
    } else if folder.join(YAML_CONFIG).is_file() {
        Some(Style::Yaml)
    } else {
        None
    }
}

fn root_above(file: &Path) -> Option<(PathBuf, Style)> {
    file.ancestors()
        .skip(1)
        .find_map(|folder| style_of(folder).map(|style| (folder.to_path_buf(), style)))
}

fn json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn yaml(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    serde_yaml_ng::from_str(text.trim_start_matches('\u{feff}')).map_err(|err| err.to_string())
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Bruno Collection".into())
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn folder_collection(root: &Path, style: Style) -> Imported {
    let mut notes = Vec::new();
    let fallback = folder_name(root);
    let (name, top) = match style {
        Style::Bru => {
            let name = json(&root.join(BRU_CONFIG))
                .and_then(|config| config.get("name").and_then(Value::as_str).map(str::to_string))
                .filter(|name| !name.is_empty())
                .unwrap_or(fallback);
            let top = std::fs::read_to_string(root.join("collection.bru"))
                .map(|text| bru::level(&text, &name, &mut notes))
                .unwrap_or_default();
            (name, top)
        }
        Style::Yaml => {
            let config = yaml(&root.join(YAML_CONFIG)).unwrap_or(Value::Null);
            let name = open::name(&config).unwrap_or(fallback);
            let top = open::level(&config, &name, &mut notes);
            (name, top)
        }
    };
    let mut children = walk(root, style, &top.headers, &name, &mut notes, true);
    anchor_files(&mut children, root);
    let environments = folder_environments(&root.join(ENVIRONMENTS), style, &mut notes);
    Imported::Collection(collection(name, top, environments, children, notes))
}

fn walk(folder: &Path, style: Style, headers: &[KeyValue], at: &str, notes: &mut Vec<Note>, top: bool) -> Vec<Node> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    let mut nodes = Vec::new();
    for path in entries {
        let name = folder_name(&path);
        if name.starts_with('.') || IGNORED.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            if (top && name == ENVIRONMENTS) || is_link(&path) {
                continue;
            }
            let level = folder_level(&path, style, &format!("{at} / {name}"), notes);
            let name = level.name.clone().unwrap_or(name);
            let at = format!("{at} / {name}");
            let inherited = inherited(headers, &level);
            nodes.push(Node::Folder {
                children: walk(&path, style, &inherited, &at, notes, false),
                variables: as_variables(&level.variables),
                auth: level.auth.unwrap_or(Credentials::Inherit),
                name,
            });
            continue;
        }
        if let Some(request) = request_file(&path, style, at, headers, notes) {
            nodes.push(Node::Request(request));
        }
    }
    nodes
}

fn anchor_files(nodes: &mut [Node], root: &Path) {
    for node in nodes {
        match node {
            Node::Folder { children, .. } => anchor_files(children, root),
            Node::Request(request) => {
                let files = request.body.form.iter_mut().filter(|field| field.file);
                for field in files.filter(|field| is_relative_path(&field.value)) {
                    field.value = root.join(&field.value).to_string_lossy().into_owned();
                }
            }
        }
    }
}

fn is_relative_path(value: &str) -> bool {
    !value.is_empty() && !value.starts_with("{{") && !Path::new(value).has_root()
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

fn folder_level(folder: &Path, style: Style, at: &str, notes: &mut Vec<Note>) -> Level {
    match style {
        Style::Bru => std::fs::read_to_string(folder.join("folder.bru"))
            .map(|text| bru::level(&text, at, notes))
            .unwrap_or_default(),
        Style::Yaml => yaml(&folder.join("folder.yml"))
            .map(|value| open::level(&value, at, notes))
            .unwrap_or_default(),
    }
}

fn inherited(headers: &[KeyValue], level: &Level) -> Vec<KeyValue> {
    let mut own = level.headers.clone();
    inherit_headers(headers, &mut own);
    own
}

fn request_file(
    path: &Path,
    style: Style,
    at: &str,
    headers: &[KeyValue],
    notes: &mut Vec<Note>,
) -> Option<RequestFileContent> {
    let file_name = folder_name(path).to_lowercase();
    let extension = path.extension().map(|ext| ext.to_string_lossy().to_lowercase());
    let unreadable = |notes: &mut Vec<Note>| {
        note(notes, &format!("{at} / {}", folder_name(path)), "a file Arc couldn't read", Skipped::Unreadable);
        None
    };
    match (style, extension.as_deref()) {
        (Style::Bru, Some("bru")) if file_name != "folder.bru" && file_name != "collection.bru" => {
            match std::fs::read_to_string(path) {
                Ok(text) => bru::request(&text, &stem(path), at, headers, notes),
                Err(_) => unreadable(notes),
            }
        }
        (Style::Yaml, Some("yml" | "yaml")) if file_name != "folder.yml" && file_name != YAML_CONFIG => {
            match yaml(path) {
                Ok(value) => open::request(&value, &stem(path), at, headers, notes),
                Err(_) => unreadable(notes),
            }
        }
        _ => None,
    }
}

fn folder_environments(folder: &Path, style: Style, notes: &mut Vec<Note>) -> Vec<Environment> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|path| {
            let extension = path.extension()?.to_string_lossy().to_lowercase();
            match (style, extension.as_str()) {
                (Style::Bru, "bru") => {
                    let text = std::fs::read_to_string(path).ok()?;
                    Some(bru::environment(&text, &stem(path), notes))
                }
                (Style::Yaml, "yml" | "yaml") => Some(open::environment(&yaml(path).ok()?, &stem(path), notes)),
                _ => None,
            }
        })
        .collect()
}

fn bundled(value: &Value) -> Imported {
    let mut notes = Vec::new();
    let name = open::name(value).unwrap_or_else(|| "Bruno Collection".into());
    let top = open::level(value, &name, &mut notes);
    let children = bundled_items(value.get("items"), &top.headers, &name, &mut notes);
    let environments = value
        .pointer("/config/environments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|environment| open::environment(environment, "Bruno Environment", &mut notes))
        .collect();
    Imported::Collection(collection(name, top, environments, children, notes))
}

fn bundled_items(items: Option<&Value>, headers: &[KeyValue], at: &str, notes: &mut Vec<Note>) -> Vec<Node> {
    let mut nodes = Vec::new();
    for item in items.and_then(Value::as_array).into_iter().flatten() {
        if open::kind(item) == "folder" {
            let name = open::name(item).unwrap_or_else(|| "Untitled".into());
            let at = format!("{at} / {name}");
            let level = open::level(item, &at, notes);
            let inherited = inherited(headers, &level);
            nodes.push(Node::Folder {
                children: bundled_items(item.get("items"), &inherited, &at, notes),
                variables: as_variables(&level.variables),
                auth: level.auth.unwrap_or(Credentials::Inherit),
                name,
            });
        } else if let Some(request) = open::request(item, "Untitled", at, headers, notes) {
            nodes.push(Node::Request(request));
        }
    }
    nodes
}

fn exported(value: &Value) -> Imported {
    let mut notes = Vec::new();
    let name = open::text(value.get("name"));
    let name = if name.is_empty() { "Bruno Collection".to_string() } else { name };
    let top = export::level(value, &name, &mut notes);
    let children = exported_items(value.get("items"), &top.headers, &name, &mut notes);
    let environments = value
        .get("environments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|environment| export::environment(environment, &mut notes))
        .collect();
    Imported::Collection(collection(name, top, environments, children, notes))
}

fn exported_items(items: Option<&Value>, headers: &[KeyValue], at: &str, notes: &mut Vec<Note>) -> Vec<Node> {
    let mut nodes = Vec::new();
    for item in items.and_then(Value::as_array).into_iter().flatten() {
        if export::kind(item) == "folder" {
            let name = open::text(item.get("name"));
            let name = if name.is_empty() { "Untitled".to_string() } else { name };
            let at = format!("{at} / {name}");
            let level = export::level(item, &at, notes);
            let inherited = inherited(headers, &level);
            nodes.push(Node::Folder {
                children: exported_items(item.get("items"), &inherited, &at, notes),
                variables: as_variables(&level.variables),
                auth: level.auth.unwrap_or(Credentials::Inherit),
                name,
            });
        } else if let Some(request) = export::request(item, at, headers, notes) {
            nodes.push(Node::Request(request));
        }
    }
    nodes
}

fn collection(name: String, top: Level, environments: Vec<Environment>, children: Vec<Node>, notes: Vec<Note>) -> Collection {
    Collection {
        name,
        auth: top.auth.unwrap_or(Credentials::Inherit),
        variables: as_variables(&top.variables),
        environments,
        children,
        notes,
    }
}
