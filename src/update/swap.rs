use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn replace(program: &Path, fresh: &Path) -> io::Result<()> {
    let previous = previous(program);
    let incoming = beside(program, "new");
    remove(&previous)?;
    fs::copy(fresh, &incoming)?;
    fs::set_permissions(&incoming, fs::metadata(program)?.permissions())?;
    fs::rename(program, &previous)?;
    fs::rename(&incoming, program).inspect_err(|_| {
        let _ = fs::rename(&previous, program);
    })
}

pub fn was_replaced(program: &Path) -> bool {
    previous(program).exists()
}

pub fn clear_previous(program: &Path) -> io::Result<()> {
    remove(&previous(program))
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
