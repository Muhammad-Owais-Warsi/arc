use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const LARGEST_KEPT_BODY: usize = 5 * 1024 * 1024;
pub const DEFAULT_KEPT: usize = 20;

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub id: u64,
    pub sent_at: i64,
    #[serde(default)]
    pub environment: String,
    pub status_code: u16,
    pub status_text: String,
    pub duration_us: u64,
    pub size: usize,
    #[serde(default)]
    pub cut: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sizes {
    pub headers: usize,
    pub body: usize,
    pub total: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: Option<String>,
    pub path: Option<String>,
    pub expires: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub summary: Summary,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    #[serde(default)]
    pub raw_base64: Option<String>,
    #[serde(default)]
    pub cookies: Vec<Cookie>,
    pub sent: Sizes,
    pub received: Sizes,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    place: String,
    entries: Vec<Summary>,
}

fn root() -> PathBuf {
    super::folders::local_dir().join("history")
}

fn folder_for(place: &str) -> PathBuf {
    let digest = Sha256::digest(place.as_bytes());
    let name: String = digest[..16].iter().map(|byte| format!("{byte:02x}")).collect();
    root().join(name)
}

fn index_path(folder: &Path) -> PathBuf {
    folder.join("index.bin")
}

fn entry_path(folder: &Path, id: u64) -> PathBuf {
    folder.join(format!("{id}.bin"))
}

fn read_sealed<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let sealed = std::fs::read(path).ok()?;
    serde_json::from_slice(&super::vault::open(&sealed)?).ok()
}

fn write_sealed<T: Serialize>(path: &Path, value: &T) -> Option<()> {
    let sealed = super::vault::seal(&serde_json::to_vec(value).ok()?)?;
    std::fs::create_dir_all(path.parent()?).ok()?;
    super::atomic::write(path, sealed).ok()
}

fn index_of(folder: &Path) -> Index {
    read_sealed(&index_path(folder)).unwrap_or_default()
}

pub fn list(request: &Path) -> Vec<Summary> {
    index_of(&folder_for(&super::secrets::place_of(request))).entries
}

pub fn load(request: &Path, id: u64) -> Option<Saved> {
    read_sealed(&entry_path(&folder_for(&super::secrets::place_of(request)), id))
}

pub fn latest(request: &Path) -> Option<Saved> {
    let newest = list(request).into_iter().next()?;
    load(request, newest.id)
}

pub fn add(request: &Path, saved: Saved, keep: usize) -> Vec<Summary> {
    if keep == 0 {
        return list(request);
    }
    let place = super::secrets::place_of(request);
    let folder = folder_for(&place);
    let _guard = LOCK.lock();
    let mut index = index_of(&folder);
    index.place = place;
    let mut saved = trimmed(saved);
    let newest = index.entries.first().map_or(0, |entry| entry.id + 1);
    saved.summary.id = (saved.summary.sent_at.max(0) as u64).max(newest);
    if write_sealed(&entry_path(&folder, saved.summary.id), &saved).is_none() {
        return index.entries;
    }
    index.entries.insert(0, saved.summary);
    for gone in index.entries.split_off(keep.min(index.entries.len())) {
        let _ = std::fs::remove_file(entry_path(&folder, gone.id));
    }
    let _ = write_sealed(&index_path(&folder), &index);
    index.entries
}

fn trimmed(mut saved: Saved) -> Saved {
    if saved.body.len() > LARGEST_KEPT_BODY {
        let mut end = LARGEST_KEPT_BODY;
        while !saved.body.is_char_boundary(end) {
            end -= 1;
        }
        saved.body.truncate(end);
        saved.summary.cut = true;
    }
    if saved.raw_base64.as_ref().is_some_and(|raw| raw.len() > LARGEST_KEPT_BODY / 3 * 4) {
        saved.raw_base64 = None;
        saved.summary.cut = true;
    }
    saved
}

pub fn clear(request: &Path) {
    let _guard = LOCK.lock();
    let _ = std::fs::remove_dir_all(folder_for(&super::secrets::place_of(request)));
}

pub fn moved(from: &Path, to: &Path) {
    let from = super::secrets::place_of(from);
    let to = super::secrets::place_of(to);
    let _guard = LOCK.lock();
    let Ok(folders) = std::fs::read_dir(root()) else {
        return;
    };
    for folder in folders.flatten().map(|entry| entry.path()) {
        let mut index = index_of(&folder);
        let Some(rest) = index.place.strip_prefix(&from) else {
            continue;
        };
        if !rest.is_empty() && !rest.starts_with('/') {
            continue;
        }
        index.place = format!("{to}{rest}");
        let target = folder_for(&index.place);
        if target.exists() || std::fs::rename(&folder, &target).is_err() {
            continue;
        }
        let _ = write_sealed(&index_path(&target), &index);
    }
}
