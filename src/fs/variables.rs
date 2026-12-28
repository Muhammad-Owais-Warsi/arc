use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use super::folder::FOLDER_FILE;
use super::scope::{Found, Layer, Place, Scope};
use super::variable::Variable;

struct Current {
    request: Option<PathBuf>,
    own: Vec<Variable>,
    claimed: bool,
    scope: Option<(u64, Arc<Scope>)>,
}

static CURRENT: RwLock<Current> = RwLock::new(Current {
    request: None,
    own: Vec::new(),
    claimed: false,
    scope: None,
});

pub fn layers(request: Option<&Path>, own: &[Variable]) -> Vec<Layer> {
    let mut layers = vec![Layer::new(Place::Request, own.to_vec())];
    if let Some(root) = super::workspace::root() {
        let start = super::folder::start_folder(request, &root);
        for folder in super::folder::folders_above(&start, &root) {
            let name = folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            layers.push(Layer::new(Place::Folder(name), super::folder::read(&folder).variables));
        }
    }
    layers.push(Layer::new(Place::Workspace, super::env::workspace_variables()));
    layers
}

pub fn scope_for(request: Option<&Path>, own: &[Variable]) -> Scope {
    Scope::resolve(layers(request, own), &super::env::read_active())
}

pub fn scope_of_file(request: Option<&Path>) -> Scope {
    let own = request
        .map(|path| super::request::load(path).variables)
        .unwrap_or_default();
    scope_for(request, &own)
}

pub fn set_current(request: Option<&Path>, own: &[Variable]) {
    publish(request, own, true);
}

pub fn offer_current(request: Option<&Path>, own: &[Variable]) {
    if CURRENT.read().is_ok_and(|current| !current.claimed) {
        publish(request, own, false);
    }
}

fn publish(request: Option<&Path>, own: &[Variable], claimed: bool) {
    let unchanged = CURRENT.read().is_ok_and(|current| {
        current.request.as_deref() == request && current.own == own && current.claimed == claimed
    });
    if unchanged {
        return;
    }
    if let Ok(mut current) = CURRENT.write() {
        current.request = request.map(Path::to_path_buf);
        current.own = own.to_vec();
        current.claimed = claimed;
        current.scope = None;
    }
}

pub fn current() -> Arc<Scope> {
    let generation = super::variable::generation();
    let cached = CURRENT.read().ok().and_then(|current| current.scope.clone());
    if let Some((_, scope)) = cached.filter(|(made, _)| *made == generation) {
        return scope;
    }
    let (request, own) = CURRENT
        .read()
        .map(|current| (current.request.clone(), current.own.clone()))
        .unwrap_or_default();
    let scope = Arc::new(scope_for(request.as_deref(), &own));
    if let Ok(mut current) = CURRENT.write() {
        if current.request == request && current.own == own {
            current.scope = Some((generation, scope.clone()));
        }
    }
    scope
}

pub fn start_folder() -> Option<PathBuf> {
    let root = super::workspace::root()?;
    let request = CURRENT.read().ok().and_then(|current| current.request.clone());
    Some(super::folder::start_folder(request.as_deref(), &root))
}

pub fn home_of(name: &str, found: &Found) -> Option<Target> {
    match &found.place {
        Place::Request => None,
        Place::Workspace => Some(Target::Workspace),
        Place::Folder(folder) => destinations(&start_folder()?).into_iter().find_map(|(label, target)| {
            let Target::Folder(path) = &target else {
                return None;
            };
            let holds = super::folder::read(path)
                .variables
                .iter()
                .any(|kept| kept.key == name && kept.environment == found.environment);
            (label == *folder && holds).then_some(target)
        }),
    }
}

pub fn invalidate() {
    super::variable::changed();
}

pub fn names() -> Vec<String> {
    current().names()
}

pub fn lookup(name: &str) -> Option<String> {
    current().value(name).map(str::to_string)
}

pub fn is_defined(name: &str) -> bool {
    current().contains(name)
}

pub fn values() -> HashMap<String, String> {
    current().values()
}

pub fn interpolate(input: &str) -> String {
    current().interpolate(input)
}

pub fn rename(old: &str, new: &str) -> io::Result<Option<PathBuf>> {
    rename_environment(old, new)?;
    super::env::rename(old, new)
}

pub fn delete(name: &str) -> io::Result<Option<PathBuf>> {
    delete_environment(name)?;
    super::env::delete(name)
}

pub fn clone(from: &str, to: &str) -> io::Result<Option<PathBuf>> {
    let saved = super::env::clone(from, to)?;
    clone_environment(from, to)?;
    Ok(saved)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub values: usize,
    pub places: usize,
}

impl Usage {
    pub fn note(&self) -> String {
        if self.values == 0 {
            return "No values use it".to_string();
        }
        format!(
            "Removes {} from {}",
            counted(self.values, "value"),
            counted(self.places, "place")
        )
    }

    fn add(&mut self, values: usize) {
        if values > 0 {
            self.values += values;
            self.places += 1;
        }
    }
}

fn counted(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        count => format!("{count} {noun}s"),
    }
}

pub fn usage(environment: &str) -> Usage {
    let mut usage = Usage::default();
    usage.add(super::env::read_rows(environment).len());
    let Some(root) = super::workspace::root() else {
        return usage;
    };
    let mut files = Vec::new();
    collect(&root, &mut files);
    for file in files {
        let tagged = variables_in(&file)
            .iter()
            .filter(|variable| variable.environment == environment)
            .count();
        usage.add(tagged);
    }
    usage
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    Workspace,
    Folder(PathBuf),
    Request(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Sighting {
    pub variable: Variable,
    pub spot: Spot,
    pub place: String,
}

pub fn sightings() -> Vec<Sighting> {
    let mut found: Vec<Sighting> = super::env::workspace_variables()
        .into_iter()
        .map(|variable| Sighting {
            variable,
            spot: Spot::Workspace,
            place: "Workspace".to_string(),
        })
        .collect();
    let Some(root) = super::workspace::root() else {
        return found;
    };
    let mut files = Vec::new();
    collect(&root, &mut files);
    files.sort();
    for file in files {
        let spot = match file.file_name().is_some_and(|name| name == FOLDER_FILE) {
            true => Spot::Folder(file.parent().map(Path::to_path_buf).unwrap_or_default()),
            false => Spot::Request(file.clone()),
        };
        let place = place_of(&root, &spot);
        found.extend(variables_in(&file).into_iter().map(|variable| Sighting {
            variable,
            spot: spot.clone(),
            place: place.clone(),
        }));
    }
    found.sort_by_cached_key(|sighting| (sighting.variable.key.to_lowercase(), sighting.place.clone()));
    found
}

fn place_of(root: &Path, spot: &Spot) -> String {
    let path = match spot {
        Spot::Workspace => return "Workspace".to_string(),
        Spot::Folder(path) => path.clone(),
        Spot::Request(path) => path.with_extension(""),
    };
    let parts: Vec<String> = path
        .strip_prefix(root)
        .unwrap_or(&path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    match parts.is_empty() {
        true => root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
        false => parts.join(" / "),
    }
}

fn variables_in(file: &Path) -> Vec<Variable> {
    if file.file_name().is_some_and(|name| name == FOLDER_FILE) {
        return file.parent().map(|folder| super::folder::read(folder).variables).unwrap_or_default();
    }
    super::request::read(file)
        .ok()
        .and_then(|value| value.get("variables").cloned())
        .and_then(|variables| serde_json::from_value(variables).ok())
        .unwrap_or_default()
}

fn rename_environment(old: &str, new: &str) -> io::Result<()> {
    change_everywhere(|variables| {
        let mut changed = false;
        for variable in variables.iter_mut().filter(|variable| variable.environment == old) {
            variable.environment = new.to_string();
            changed = true;
        }
        changed
    })
}

fn delete_environment(name: &str) -> io::Result<()> {
    change_everywhere(|variables| {
        let before = variables.len();
        variables.retain(|variable| variable.environment != name);
        variables.len() != before
    })
}

fn clone_environment(from: &str, to: &str) -> io::Result<()> {
    change_everywhere(|variables| copy_tagged(variables, from, to))
}

pub fn copy_tagged(variables: &mut Vec<Variable>, from: &str, to: &str) -> bool {
    let copies: Vec<Variable> = variables
        .iter()
        .filter(|variable| variable.environment == from)
        .filter(|variable| {
            !variables
                .iter()
                .any(|kept| kept.environment == to && kept.key == variable.key)
        })
        .map(|variable| Variable {
            environment: to.to_string(),
            ..variable.clone()
        })
        .collect();
    let changed = !copies.is_empty();
    variables.extend(copies);
    changed
}

fn change_everywhere(change: impl Fn(&mut Vec<Variable>) -> bool) -> io::Result<()> {
    let Some(root) = super::workspace::root() else {
        return Ok(());
    };
    let mut files = Vec::new();
    collect(&root, &mut files);
    for file in files {
        if file.file_name().is_some_and(|name| name == FOLDER_FILE) {
            let Some(folder) = file.parent() else {
                continue;
            };
            let mut saved = super::folder::read(folder);
            if change(&mut saved.variables) {
                super::folder::write(folder, &saved)?;
            }
        } else {
            let Ok(value) = super::request::read(&file) else {
                continue;
            };
            if value.get("variables").is_none() {
                continue;
            }
            let Ok(mut content) = serde_json::from_value::<super::request::RequestFileContent>(value) else {
                continue;
            };
            if change(&mut content.variables) {
                super::request::write(&file, &content)?;
            }
        }
    }
    invalidate();
    Ok(())
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && !name.starts_with('.') && !kind.is_symlink() {
            collect(&path, files);
        } else if kind.is_file() && (name == FOLDER_FILE || (!name.starts_with('.') && name.ends_with(".json"))) {
            files.push(path);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Folder(PathBuf),
    Workspace,
}

pub fn destinations(start: &Path) -> Vec<(String, Target)> {
    let mut found = Vec::new();
    if let Some(root) = super::workspace::root() {
        for folder in super::folder::folders_above(start, &root) {
            let name = folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            found.push((name, Target::Folder(folder)));
        }
    }
    found.push(("Workspace".to_string(), Target::Workspace));
    found
}

pub fn defined_above(start: &Path) -> HashMap<String, String> {
    let mut found = HashMap::new();
    for (label, target) in destinations(start) {
        let variables = match &target {
            Target::Folder(folder) => super::folder::read(folder).variables,
            Target::Workspace => super::env::workspace_variables(),
        };
        for variable in variables.into_iter().filter(|variable| variable.active) {
            found.entry(variable.key).or_insert_with(|| label.clone());
        }
    }
    found
}

pub fn copy_into(target: &Target, variable: &Variable) -> io::Result<()> {
    match target {
        Target::Folder(folder) => {
            let mut saved = super::folder::read(folder);
            upsert(&mut saved.variables, variable.clone());
            super::folder::write(folder, &saved)
        }
        Target::Workspace => {
            let name = variable.environment_label().to_string();
            let mut rows: Vec<Variable> = super::env::read_rows(&name)
                .into_iter()
                .map(|row| Variable {
                    key: row.key,
                    value: row.value,
                    active: row.active,
                    environment: variable.environment.clone(),
                    secret: false,
                })
                .collect();
            upsert(&mut rows, variable.clone());
            let rows = rows
                .into_iter()
                .map(|row| super::request::KeyValue {
                    key: row.key,
                    value: row.value,
                    active: row.active,
                })
                .collect();
            super::env::set_variables(&name, rows).map(|_| ())
        }
    }
}

pub fn upsert(variables: &mut Vec<Variable>, variable: Variable) {
    match variables
        .iter_mut()
        .find(|kept| kept.key == variable.key && kept.environment == variable.environment)
    {
        Some(kept) => *kept = variable,
        None => variables.push(variable),
    }
}

pub fn request_for(content: &super::request::RequestFileContent, path: Option<&Path>) -> crate::http::HttpRequest {
    crate::http::HttpRequest::from_file_content(content).within(scope_for(path, &content.variables))
}
