use std::io;
use std::path::PathBuf;

use super::{atomic, workspace};

fn marker() -> PathBuf {
    workspace::config_dir().join(".setup-finished")
}

pub fn is_finished() -> bool {
    marker().exists()
}

pub fn finish() -> io::Result<()> {
    atomic::write(&marker(), "")
}
