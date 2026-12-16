use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use crate::fs::atomic;

pub struct HiddenThreads {
    path: PathBuf,
    ids: BTreeSet<String>,
}

impl HiddenThreads {
    pub fn load(path: PathBuf) -> Self {
        let ids = atomic::load_or_preserve(&path, |text| serde_json::from_str(text).ok())
            .ok()
            .and_then(|loaded| loaded.value)
            .unwrap_or_default();
        Self { path, ids }
    }

    pub fn contains(&self, thread: &str) -> bool {
        self.ids.contains(thread)
    }

    pub fn hide(&mut self, thread: &str) -> io::Result<()> {
        self.ids.insert(thread.to_string());
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        atomic::write(&self.path, serde_json::to_string_pretty(&self.ids)?)
    }
}
