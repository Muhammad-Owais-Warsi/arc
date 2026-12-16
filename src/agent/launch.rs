use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::registry::Variables;

const RECORD: &str = "installed.json";

#[cfg(windows)]
const EXTENSIONS: &[&str] = &["exe", "cmd", "bat"];
#[cfg(not(windows))]
const EXTENSIONS: &[&str] = &[""];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Variables,
}

impl Launch {
    pub fn names(&self, program: &str) -> bool {
        let stem = |path: &Path| path.file_stem().map(OsStr::to_ascii_lowercase);
        stem(&self.program) == stem(Path::new(program))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Installed {
    pub name: String,
    pub version: String,
    pub launch: Launch,
}

impl Installed {
    pub fn read(folder: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(folder.join(RECORD)).ok()?;
        let installed: Self = serde_json::from_str(&text).ok()?;
        let is_there = installed.launch.program.is_file()
            && installed
                .launch
                .args
                .first()
                .map(Path::new)
                .filter(|script| script.is_absolute())
                .is_none_or(Path::is_file);
        is_there.then_some(installed)
    }

    pub fn write(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::write(folder.join(RECORD), serde_json::to_string_pretty(self)?)
    }
}

pub fn search_path() -> OsString {
    let known = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&known).collect();
    for folder in usual_folders() {
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    std::env::join_paths(folders).unwrap_or(known)
}

fn usual_folders() -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_default();
    let mut folders = vec![
        home.join(".opencode/bin"),
        home.join(".bun/bin"),
        home.join(".local/bin"),
    ];
    if cfg!(windows) {
        folders.extend(dirs::config_dir().map(|roaming| roaming.join("npm")));
        folders.extend(std::env::var_os("ProgramFiles").map(|all| Path::new(&all).join("nodejs")));
    } else {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    folders
}

pub fn find_program(name: &str, search: &OsStr) -> Option<PathBuf> {
    let direct = Path::new(name);
    if direct.is_absolute() {
        return direct.is_file().then(|| direct.to_path_buf());
    }
    std::env::split_paths(search)
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| {
            let exact = direct.extension().is_some().then(|| folder.join(name));
            let guesses = EXTENSIONS.iter().map(move |extension| match *extension {
                "" => folder.join(name),
                extension => folder.join(format!("{name}.{extension}")),
            });
            exact.into_iter().chain(guesses)
        })
        .find(|candidate| candidate.is_file())
}
