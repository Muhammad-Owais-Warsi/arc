use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::disk_image;

pub fn installed(program: &Path) -> PathBuf {
    bundle_of(program).unwrap_or_else(|| program.to_path_buf())
}

pub fn bundle_of(program: &Path) -> Option<PathBuf> {
    let macos = program.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_app = bundle.extension().is_some_and(|ext| ext == "app");
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && is_app)
        .then(|| bundle.to_path_buf())
}

pub fn stage(program: &Path, fresh: &Path) -> io::Result<PathBuf> {
    let target = installed(program);
    let incoming = staged(program);
    remove(&incoming)?;
    if target == program {
        fs::copy(fresh, &incoming)?;
        fs::set_permissions(&incoming, fs::metadata(program)?.permissions())?;
    } else {
        disk_image::unpack(fresh, &incoming)?;
    }
    Ok(staged_program(program))
}

pub fn staged(program: &Path) -> PathBuf {
    beside(&installed(program), "new")
}

pub fn staged_program(program: &Path) -> PathBuf {
    let target = installed(program);
    match program.strip_prefix(&target) {
        Ok(inner) if !inner.as_os_str().is_empty() => staged(program).join(inner),
        _ => staged(program),
    }
}

pub fn replace(program: &Path) -> io::Result<()> {
    let target = installed(program);
    let previous = previous(program);
    let incoming = staged(program);
    if !staged_program(program).is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no new version is waiting"));
    }
    remove(&previous)?;
    fs::rename(&target, &previous)?;
    fs::rename(&incoming, &target).inspect_err(|_| {
        let _ = fs::rename(&previous, &target);
    })
}

pub fn undo(program: &Path) -> io::Result<()> {
    let target = installed(program);
    let previous = previous(program);
    if !previous.exists() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "the old version is gone"));
    }
    remove(&target)?;
    fs::rename(previous, target)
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
    beside(&installed(program), "old")
}

fn beside(target: &Path, mark: &str) -> PathBuf {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    target.with_file_name(format!("{name}.{mark}"))
}

fn remove(target: &Path) -> io::Result<()> {
    let removed = match fs::symlink_metadata(target) {
        Ok(found) if found.is_dir() => fs::remove_dir_all(target),
        Ok(_) => fs::remove_file(target),
        Err(err) => Err(err),
    };
    match removed {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}
