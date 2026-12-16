use std::io;
use std::path::PathBuf;

use super::history::{PastThread, newest_first};
use crate::fs::atomic;

pub struct ThreadIndex {
    path: PathBuf,
    threads: Vec<PastThread>,
}

impl ThreadIndex {
    pub fn load(path: PathBuf, is_kept: impl Fn(&str) -> bool) -> Self {
        let mut threads: Vec<PastThread> = atomic::load_or_preserve(&path, |text| serde_json::from_str(text).ok())
            .ok()
            .and_then(|loaded| loaded.value)
            .unwrap_or_default();
        threads.retain(|thread| is_kept(&thread.workspace));
        Self { path, threads }
    }

    pub fn threads(&self) -> &[PastThread] {
        &self.threads
    }

    pub fn absorb(
        &mut self,
        agent: &str,
        listed: Vec<PastThread>,
        open: Option<&str>,
    ) -> io::Result<()> {
        self.threads.retain(|thread| {
            let is_listed = listed.iter().any(|found| found.id == thread.id);
            !is_listed && (thread.agent != agent || open == Some(thread.id.as_str()))
        });
        self.threads.extend(listed);
        self.save()
    }

    pub fn touch(&mut self, thread: PastThread, is_lasting: bool) -> io::Result<()> {
        match self.threads.iter_mut().find(|known| known.id == thread.id) {
            Some(known) => known.updated = thread.updated,
            None => self.threads.push(thread),
        }
        newest_first(&mut self.threads);
        if is_lasting { self.save() } else { Ok(()) }
    }

    pub fn rename(&mut self, id: &str, title: &str) -> io::Result<()> {
        match self.threads.iter_mut().find(|known| known.id == id) {
            Some(known) => {
                known.title = title.to_string();
                self.save()
            }
            None => Ok(()),
        }
    }

    pub fn remove(&mut self, id: &str) -> io::Result<()> {
        self.threads.retain(|thread| thread.id != id);
        self.save()
    }

    fn save(&mut self) -> io::Result<()> {
        newest_first(&mut self.threads);
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        atomic::write(&self.path, serde_json::to_string_pretty(&self.threads)?)
    }
}
