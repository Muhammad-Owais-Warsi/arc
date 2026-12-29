use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

static LOCK: Mutex<()> = Mutex::new(());

const SHELVES: &[&str] = &["responses", "stress"];

pub trait Shelved: Clone + Serialize + DeserializeOwned {
    fn id(&self) -> u64;
    fn set_id(&mut self, id: u64);
    fn started_at(&self) -> i64;
}

#[derive(Serialize, Deserialize)]
#[serde(bound = "S: Shelved")]
struct Index<S: Shelved> {
    place: String,
    entries: Vec<S>,
}

impl<S: Shelved> Default for Index<S> {
    fn default() -> Self {
        Self {
            place: String::new(),
            entries: Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Shelf(&'static str);

pub const RESPONSES: Shelf = Shelf("responses");
pub const STRESS_RUNS: Shelf = Shelf("stress");

fn root() -> PathBuf {
    super::folders::local_dir().join("history")
}

fn request_folder(place: &str) -> PathBuf {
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

#[derive(Serialize, Deserialize)]
struct Placed {
    place: String,
}

impl Shelf {
    fn folder(self, request: &Path) -> (String, PathBuf) {
        let place = super::secrets::place_of(request);
        let folder = request_folder(&place).join(self.0);
        (place, folder)
    }

    fn index<S: Shelved>(folder: &Path) -> Index<S> {
        read_sealed(&index_path(folder)).unwrap_or_default()
    }

    pub fn list<S: Shelved>(self, request: &Path) -> Vec<S> {
        Self::index(&self.folder(request).1).entries
    }

    pub fn load<T: DeserializeOwned>(self, request: &Path, id: u64) -> Option<T> {
        read_sealed(&entry_path(&self.folder(request).1, id))
    }

    pub fn add<S: Shelved, T: Serialize>(
        self,
        request: &Path,
        mut summary: S,
        keep: usize,
        item: impl FnOnce(&S) -> T,
    ) -> Vec<S> {
        if keep == 0 {
            return self.list(request);
        }
        let (place, folder) = self.folder(request);
        let _guard = LOCK.lock();
        let mut index: Index<S> = Self::index(&folder);
        index.place = place;
        let newest = index.entries.first().map_or(0, |entry| entry.id() + 1);
        summary.set_id((summary.started_at().max(0) as u64).max(newest));
        if write_sealed(&entry_path(&folder, summary.id()), &item(&summary)).is_none() {
            return index.entries;
        }
        index.entries.insert(0, summary);
        for gone in index.entries.split_off(keep.min(index.entries.len())) {
            let _ = std::fs::remove_file(entry_path(&folder, gone.id()));
        }
        let _ = write_sealed(&index_path(&folder), &index);
        index.entries
    }

    pub fn clear(self, request: &Path) {
        let (_, folder) = self.folder(request);
        let _guard = LOCK.lock();
        let _ = std::fs::remove_dir_all(&folder);
        if let Some(parent) = folder.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

fn place_in(folder: &Path) -> Option<String> {
    SHELVES
        .iter()
        .find_map(|shelf| read_sealed::<Placed>(&index_path(&folder.join(shelf))))
        .map(|placed| placed.place)
}

fn set_place(folder: &Path, place: &str) {
    for shelf in SHELVES {
        let path = index_path(&folder.join(shelf));
        let Some(mut index) = read_sealed::<serde_json::Value>(&path) else {
            continue;
        };
        index["place"] = serde_json::Value::from(place);
        let _ = write_sealed(&path, &index);
    }
}

pub fn moved(from: &Path, to: &Path) {
    let from = super::secrets::place_of(from);
    let to = super::secrets::place_of(to);
    let _guard = LOCK.lock();
    let Ok(folders) = std::fs::read_dir(root()) else {
        return;
    };
    for folder in folders.flatten().map(|entry| entry.path()) {
        let Some(place) = place_in(&folder) else {
            continue;
        };
        let Some(rest) = place.strip_prefix(&from) else {
            continue;
        };
        if !rest.is_empty() && !rest.starts_with('/') {
            continue;
        }
        let place = format!("{to}{rest}");
        let target = request_folder(&place);
        if target.exists() || std::fs::rename(&folder, &target).is_err() {
            continue;
        }
        set_place(&target, &place);
    }
}
