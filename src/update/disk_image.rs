use std::io;
use std::path::Path;

#[cfg(target_os = "macos")]
pub fn unpack(image: &Path, into: &Path) -> io::Result<()> {
    use std::ffi::OsStr;

    let mount = std::env::temp_dir().join(format!("arc-update-{}", std::process::id()));
    run(
        "hdiutil",
        [
            OsStr::new("attach"),
            OsStr::new("-nobrowse"),
            OsStr::new("-readonly"),
            OsStr::new("-noautoopen"),
            OsStr::new("-mountpoint"),
            mount.as_os_str(),
            image.as_os_str(),
        ],
    )?;
    let copied = app_in(&mount).and_then(|app| run("ditto", [app.as_os_str(), into.as_os_str()]));
    let _ = run("hdiutil", [OsStr::new("detach"), OsStr::new("-force"), mount.as_os_str()]);
    copied
}

#[cfg(not(target_os = "macos"))]
pub fn unpack(_image: &Path, _into: &Path) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "disk images only open on macOS"))
}

#[cfg(target_os = "macos")]
fn app_in(mount: &Path) -> io::Result<std::path::PathBuf> {
    std::fs::read_dir(mount)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "app"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the update has no app inside"))
}

#[cfg(target_os = "macos")]
fn run<'a>(program: &str, args: impl IntoIterator<Item = &'a std::ffi::OsStr>) -> io::Result<()> {
    let status = std::process::Command::new(program).args(args).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{program} failed ({status})")))
    }
}
