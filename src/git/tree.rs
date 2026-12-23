use std::collections::{BTreeMap, HashSet};

use super::changes::{Entry, Section};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Section(Section),
    Folder { section: Section, path: String, label: String, depth: usize },
    File { index: usize, depth: usize },
}

#[derive(Default)]
struct Dir<'a> {
    dirs: BTreeMap<&'a str, Dir<'a>>,
    files: Vec<(&'a str, usize)>,
}

pub fn section_key(section: Section) -> String {
    format!("{section:?}")
}

pub fn folder_key(section: Section, path: &str) -> String {
    format!("{section:?}:{path}")
}

pub fn rows(entries: &[Entry], collapsed: &HashSet<String>) -> Vec<Row> {
    let mut rows = Vec::new();
    for section in [Section::Conflict, Section::Tracked, Section::Untracked] {
        let mut root = Dir::default();
        for (index, entry) in entries.iter().enumerate().filter(|(_, entry)| entry.section == section) {
            let mut parts: Vec<&str> = entry.path.split('/').collect();
            let file = parts.pop().unwrap_or_default();
            let dir = parts.into_iter().fold(&mut root, |dir, part| dir.dirs.entry(part).or_default());
            dir.files.push((file, index));
        }
        if root.dirs.is_empty() && root.files.is_empty() {
            continue;
        }
        rows.push(Row::Section(section));
        if !collapsed.contains(&section_key(section)) {
            walk(&root, section, "", 0, collapsed, &mut rows);
        }
    }
    rows
}

fn walk(dir: &Dir, section: Section, prefix: &str, depth: usize, collapsed: &HashSet<String>, rows: &mut Vec<Row>) {
    for (name, child) in &dir.dirs {
        let mut label = name.to_string();
        let mut node = child;
        while node.files.is_empty() && node.dirs.len() == 1 {
            let (next, inner) = node.dirs.iter().next().expect("one folder");
            label = format!("{label}/{next}");
            node = inner;
        }
        let path = if prefix.is_empty() { label.clone() } else { format!("{prefix}/{label}") };
        rows.push(Row::Folder { section, path: path.clone(), label, depth });
        if !collapsed.contains(&folder_key(section, &path)) {
            walk(node, section, &path, depth + 1, collapsed, rows);
        }
    }
    let mut files = dir.files.clone();
    files.sort_by_key(|(name, _)| name.to_lowercase());
    rows.extend(files.into_iter().map(|(_, index)| Row::File { index, depth }));
}

pub fn under<'a>(entries: &'a [Entry], section: Section, folder: Option<&'a str>) -> impl Iterator<Item = &'a Entry> {
    entries.iter().filter(move |entry| {
        entry.section == section
            && folder.is_none_or(|folder| {
                entry.path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
            })
    })
}
