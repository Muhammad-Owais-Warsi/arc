use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use crate::fs::atomic;

pub struct Titles {
    path: PathBuf,
    given: BTreeMap<String, String>,
}

impl Titles {
    pub fn load(path: PathBuf) -> Self {
        let given = atomic::load_or_preserve(&path, |text| serde_json::from_str(text).ok())
            .ok()
            .and_then(|loaded| loaded.value)
            .unwrap_or_default();
        Self { path, given }
    }

    pub fn of(&self, thread: &str) -> Option<&str> {
        self.given.get(thread).map(String::as_str)
    }

    pub fn give(&mut self, thread: &str, title: &str) -> io::Result<()> {
        self.given.insert(thread.to_string(), title.to_string());
        self.save()
    }

    pub fn forget(&mut self, thread: &str) -> io::Result<()> {
        match self.given.remove(thread) {
            Some(_) => self.save(),
            None => Ok(()),
        }
    }

    fn save(&self) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        atomic::write(&self.path, serde_json::to_string_pretty(&self.given)?)
    }
}
