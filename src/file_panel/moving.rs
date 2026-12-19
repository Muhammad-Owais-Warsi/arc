use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub enum Refusal {
    IntoItself,
    AlreadyThere,
}

pub fn destination(item: &Path, folder: &Path) -> PathBuf {
    folder.join(item.file_name().unwrap_or_default())
}

pub fn refusal(item: &Path, folder: &Path) -> Option<Refusal> {
    if folder.starts_with(item) {
        Some(Refusal::IntoItself)
    } else if item.parent() == Some(folder) {
        Some(Refusal::AlreadyThere)
    } else {
        None
    }
}

pub fn moved_path(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    Some(if rest.as_os_str().is_empty() {
        to.to_path_buf()
    } else {
        to.join(rest)
    })
}

pub fn renamed_path(item: &Path, disk_name: &str) -> PathBuf {
    item.with_file_name(disk_name)
}

pub fn disk_name(typed: &str, is_file: bool) -> (String, String) {
    if is_file {
        let stem = typed.strip_suffix(".json").unwrap_or(typed);
        (stem.to_string(), format!("{stem}.json"))
    } else {
        (typed.to_string(), typed.to_string())
    }
}
