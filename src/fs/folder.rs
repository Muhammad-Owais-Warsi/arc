use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::atomic;
use super::request::RequestFileContent;
use super::variable::Variable;
use crate::auth::Credentials;

pub const FOLDER_FILE: &str = ".folder.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderFile {
    pub auth: Credentials,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<Variable>,
}

impl Default for FolderFile {
    fn default() -> Self {
        Self {
            auth: Credentials::Inherit,
            variables: Vec::new(),
        }
    }
}

pub struct Found<T> {
    pub value: T,
    pub folder: PathBuf,
}

fn saved(folder: &Path) -> FolderFile {
    std::fs::read_to_string(folder.join(FOLDER_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn read(folder: &Path) -> FolderFile {
    let mut file = saved(folder);
    super::secrets::fill(folder, &mut file.variables);
    file
}

fn kept(folder: &Path, variables: &[Variable]) -> Vec<Variable> {
    let mut variables = variables.to_vec();
    super::variable::mark_new_secrets(&saved(folder).variables, &mut variables);
    super::secrets::keep(folder, &variables)
}

pub fn write(folder: &Path, file: &FolderFile) -> io::Result<()> {
    let file = &FolderFile {
        auth: file.auth.clone(),
        variables: kept(folder, &file.variables),
    };
    super::variable::changed();
    let path = folder.join(FOLDER_FILE);
    if *file == FolderFile::default() {
        return match std::fs::remove_file(&path) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        };
    }
    let text = serde_json::to_vec_pretty(file).map_err(io::Error::other)?;
    atomic::write(&path, text)
}

pub fn create(folder: &Path, file: &FolderFile) -> io::Result<()> {
    let file = &FolderFile {
        auth: file.auth.clone(),
        variables: kept(folder, &file.variables),
    };
    if *file == FolderFile::default() {
        return Ok(());
    }
    let text = serde_json::to_vec_pretty(file).map_err(io::Error::other)?;
    std::fs::write(folder.join(FOLDER_FILE), text)
}

pub fn is_folder_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == FOLDER_FILE)
}

pub fn folders_above(start: &Path, root: &Path) -> Vec<PathBuf> {
    if !start.starts_with(root) {
        return vec![];
    }
    start
        .ancestors()
        .take_while(|folder| folder.starts_with(root))
        .map(Path::to_path_buf)
        .collect()
}

pub fn auth_above(start: &Path, root: &Path) -> Option<Found<Credentials>> {
    folders_above(start, root).into_iter().find_map(|folder| {
        let auth = read(&folder).auth;
        (auth != Credentials::Inherit).then_some(Found { value: auth, folder })
    })
}

pub fn start_folder(request: Option<&Path>, root: &Path) -> PathBuf {
    request
        .and_then(Path::parent)
        .filter(|folder| folder.starts_with(root))
        .unwrap_or(root)
        .to_path_buf()
}

pub fn inherit(content: &mut RequestFileContent, start: &Path, root: &Path) {
    if content.auth == Credentials::Inherit {
        content.auth = auth_above(start, root)
            .map(|found| found.value)
            .unwrap_or_default();
    }
}
