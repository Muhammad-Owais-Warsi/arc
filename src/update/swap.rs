use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn stage(program: &Path, fresh: &Path) -> io::Result<PathBuf> {
    let incoming = staged(program);
    fs::copy(fresh, &incoming)?;
    fs::set_permissions(&incoming, fs::metadata(program)?.permissions())?;
    Ok(incoming)
}

pub fn staged(program: &Path) -> PathBuf {
    beside(program, "new")
}

pub fn replace(program: &Path) -> io::Result<()> {
    let previous = previous(program);
    let incoming = staged(program);
    if !incoming.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no new version is waiting"));
    }
    remove(&previous)?;
    fs::rename(program, &previous)?;
    fs::rename(&incoming, program).inspect_err(|_| {
        let _ = fs::rename(&previous, program);
    })
}

pub fn undo(program: &Path) -> io::Result<()> {
    let previous = previous(program);
    if !previous.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "the old version is gone"));
    }
    remove(program)?;
    fs::rename(previous, program)
}

pub fn was_replaced(program: &Path) -> bool {
    previous(program).exists()
}

pub fn clear_previous(program: &Path) -> io::Result<()> {
    remove(&previous(program))
}

pub fn clear_staged(program: &Path) -> io::Result<()> {
    remove(&staged(program))
}

fn previous(program: &Path) -> PathBuf {
    beside(program, "old")
}

fn beside(program: &Path, mark: &str) -> PathBuf {
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    program.with_file_name(format!("{name}.{mark}"))
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}
