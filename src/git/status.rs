use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    Ignored,
    Added,
    Modified,
    Deleted,
    Untracked,
    Conflict,
}

#[derive(Default, PartialEq, Debug)]
pub struct GitStatus {
    entries: HashMap<PathBuf, Change>,
    folders: HashMap<PathBuf, Change>,
    ignored: Vec<PathBuf>,
}

impl GitStatus {
    pub fn from_porcelain(root: &Path, output: &str) -> Self {
        let mut status = Self::default();
        for (path, change) in parse(output) {
            let full = root.join(path.trim_end_matches('/'));
            if change == Change::Ignored {
                status.ignored.push(full);
                continue;
            }
            for folder in full.ancestors().skip(1) {
                let best = status.folders.entry(folder.to_path_buf()).or_insert(change);
                *best = (*best).max(change);
                if folder == root {
                    break;
                }
            }
            status.entries.insert(full, change);
        }
        status
    }

    pub fn change(&self, path: &Path, is_file: bool) -> Option<Change> {
        let own = if is_file {
            self.entries.get(path)
        } else {
            self.folders.get(path).or_else(|| self.entries.get(path))
        };
        own.copied().or_else(|| {
            self.ignored
                .iter()
                .any(|ignored| path.starts_with(ignored))
                .then_some(Change::Ignored)
        })
    }
}

pub fn parse(output: &str) -> Vec<(String, Change)> {
    let mut parts = output.split('\0').filter(|part| !part.is_empty());
    let mut found = Vec::new();
    while let Some(record) = parts.next() {
        let Some((code, path)) = record.split_at_checked(2) else {
            continue;
        };
        let path = path.strip_prefix(' ').unwrap_or(path);
        if code.contains('R') || code.contains('C') {
            parts.next();
        }
        if let Some(change) = classify(code) {
            found.push((path.to_string(), change));
        }
    }
    found
}

fn classify(code: &str) -> Option<Change> {
    let mut letters = code.chars();
    let index = letters.next()?;
    let worktree = letters.next()?;
    Some(match (index, worktree) {
        ('!', '!') => Change::Ignored,
        ('?', '?') => Change::Untracked,
        ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D') => Change::Conflict,
        (_, 'D') | ('D', _) => Change::Deleted,
        (_, 'M') | ('M', _) | ('R', _) | ('C', _) | (_, 'T') | ('T', _) => Change::Modified,
        ('A', _) => Change::Added,
        _ => return None,
    })
}
