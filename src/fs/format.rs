use std::io;
use std::path::Path;

use serde_json::{Map, Value};

pub const CURRENT: u64 = 1;
const FIELD: &str = "version";

pub type Upgrade = fn(&mut Value);

pub const UPGRADES: &[Upgrade] = &[];

pub fn version_of(value: &Value) -> u64 {
    value
        .get(FIELD)
        .and_then(Value::as_u64)
        .filter(|version| *version >= 1)
        .unwrap_or(1)
}

pub fn is_newer(value: &Value) -> bool {
    version_of(value) > CURRENT
}

pub fn upgrade(mut value: Value, upgrades: &[Upgrade]) -> Value {
    let from = version_of(&value) as usize;
    for step in upgrades.iter().skip(from - 1) {
        step(&mut value);
    }
    value
}

pub fn stamp(value: Value) -> Value {
    let Value::Object(fields) = value else {
        return value;
    };
    let mut stamped = Map::new();
    stamped.insert(FIELD.into(), CURRENT.into());
    stamped.extend(fields.into_iter().filter(|(key, _)| key != FIELD));
    Value::Object(stamped)
}

pub fn too_new(kind: &str, version: u64) -> String {
    format!(
        "This {kind} was saved by a newer version of Arc (file format {version}). \
         This version only understands format {CURRENT}, so it won't save over it. Update Arc to change it."
    )
}

pub fn guard(path: &Path, kind: &str) -> io::Result<()> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(());
    };
    match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
        Ok(value) if is_newer(&value) => Err(io::Error::other(too_new(kind, version_of(&value)))),
        _ => Ok(()),
    }
}
