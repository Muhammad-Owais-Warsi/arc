use std::fs::{self, File, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub struct Loaded<T> {
    pub value: Option<T>,
    pub preserved: Option<PathBuf>,
}

pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let permissions = writable_permissions(&target)?;
    let staged = staged_path(&target)?;
    let result = stage(&staged, contents.as_ref(), permissions)
        .and_then(|()| fs::rename(&staged, &target));
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

pub fn load_or_preserve<T>(
    path: &Path,
    parse: impl FnOnce(&str) -> Option<T>,
) -> io::Result<Loaded<T>> {
    let content = match fs::read(path) {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok(Loaded {
                value: None,
                preserved: None,
            });
        }
        Err(err) => return Err(err),
    };
    let value = std::str::from_utf8(&content).ok().and_then(parse);
    let preserved = match value {
        Some(_) => None,
        None => Some(preserve(path)?),
    };
    Ok(Loaded { value, preserved })
}

fn preserve(path: &Path) -> io::Result<PathBuf> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default();
    let kept = path.with_file_name(format!("{stem}.damaged-{stamp}.{extension}"));
    fs::rename(path, &kept)?;
    Ok(kept)
}

fn writable_permissions(target: &Path) -> io::Result<Option<Permissions>> {
    match fs::metadata(target) {
        Ok(metadata) if metadata.permissions().readonly() => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "The file is read-only",
        )),
        Ok(metadata) => Ok(Some(metadata.permissions())),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

fn staged_path(target: &Path) -> io::Result<PathBuf> {
    let name = target
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?
        .to_string_lossy();
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    Ok(target.with_file_name(format!(".{name}.{process}-{sequence}.tmp")))
}

fn stage(staged: &Path, contents: &[u8], permissions: Option<Permissions>) -> io::Result<()> {
    let mut file = File::create(staged)?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.write_all(contents)?;
    file.sync_all()
}
