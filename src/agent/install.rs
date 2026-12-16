use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use super::launch::{Installed, Launch, find_program, search_path};
use super::registry::{Download, Listing, Package, Source};

const SILENCE_LIMIT: Duration = Duration::from_secs(60);
const INSTALL_LIMIT: Duration = Duration::from_secs(15 * 60);
const REMOVE_ATTEMPTS: usize = 10;
const REMOVE_PAUSE: Duration = Duration::from_millis(500);
const ARCHIVES: &[&str] = &[".zip", ".tar.gz", ".tgz", ".tar.bz2", ".tar.xz", ".tar"];
const PACKAGE_FILE: &str = "package.json";
const KEPT_REASON: usize = 600;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(SILENCE_LIMIT)
        .build()
        .map_err(|err| err.to_string())
}

pub async fn install(listing: Listing, folder: PathBuf) -> Result<Installed, String> {
    let place = folder.join(&listing.version);
    clear(&place).await?;
    tokio::fs::create_dir_all(&place)
        .await
        .map_err(|err| err.to_string())?;
    let launch = match &listing.source {
        Source::Download(download) => unpack(download, &place).await,
        Source::Package(package) => add_package(package, &listing.name, &place).await,
        Source::Unavailable(reason) => Err(reason.to_string()),
    };
    let launch = match launch {
        Ok(launch) => launch,
        Err(reason) => {
            let _ = clear(&place).await;
            return Err(reason);
        }
    };
    let installed = Installed {
        name: listing.name,
        version: listing.version,
        launch,
    };
    installed.write(&folder).map_err(|err| err.to_string())?;
    remove_other_versions(&folder, &place).await;
    Ok(installed)
}

pub async fn clear(folder: &Path) -> Result<(), String> {
    let mut reason = String::new();
    for _ in 0..REMOVE_ATTEMPTS {
        match tokio::fs::remove_dir_all(folder).await {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(err) => reason = err.to_string(),
        }
        tokio::time::sleep(REMOVE_PAUSE).await;
    }
    Err(reason)
}

async fn remove_other_versions(folder: &Path, current: &Path) {
    let Ok(mut entries) = tokio::fs::read_dir(folder).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if path != current && path.is_dir() {
            let _ = tokio::fs::remove_dir_all(path).await;
        }
    }
}

async fn unpack(download: &Download, place: &Path) -> Result<Launch, String> {
    let program = place.join(&download.program);
    let is_archive = archive_kind(&download.archive).is_some();
    let target = match archive_kind(&download.archive) {
        Some(kind) => place.join(format!("download{kind}")),
        None => program.clone(),
    };
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|err| err.to_string())?;
    }
    fetch(&download.archive, &target, download.checksum.as_deref()).await?;
    if is_archive {
        extract(&target, place).await?;
        let _ = tokio::fs::remove_file(&target).await;
    }
    if !program.is_file() {
        return Err(format!("The download has no {}", download.program));
    }
    make_runnable(&program)?;
    Ok(Launch {
        program,
        args: download.args.clone(),
        env: download.env.clone(),
    })
}

fn archive_kind(link: &str) -> Option<&'static str> {
    let path = link.split(['?', '#']).next()?.to_lowercase();
    ARCHIVES.iter().find(|kind| path.ends_with(**kind)).copied()
}

async fn fetch(link: &str, target: &Path, checksum: Option<&str>) -> Result<(), String> {
    let failed = |err: reqwest::Error| format!("Could not download it: {err}");
    let mut response = client()?
        .get(link)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?;
    let mut file = tokio::fs::File::create(target)
        .await
        .map_err(|err| err.to_string())?;
    let mut digest = Sha256::new();
    while let Some(piece) = response.chunk().await.map_err(failed)? {
        digest.update(&piece);
        file.write_all(&piece).await.map_err(|err| err.to_string())?;
    }
    file.flush().await.map_err(|err| err.to_string())?;
    let found = format!("{:x}", digest.finalize());
    match checksum {
        Some(expected) if expected != found => {
            Err("The download doesn't match the registry's checksum, so it wasn't installed".into())
        }
        _ => Ok(()),
    }
}

async fn extract(archive: &Path, place: &Path) -> Result<(), String> {
    let is_zip = archive.extension() == Some(OsStr::new("zip"));
    let mut command = if is_zip && cfg!(target_os = "linux") {
        let mut command = quiet(Path::new("unzip"));
        command.arg("-q").arg(archive).arg("-d").arg(place);
        command
    } else {
        let mut command = quiet(&system_tar());
        command.arg("-xf").arg(archive).arg("-C").arg(place);
        command
    };
    finish(&mut command, "Could not unpack it").await
}

fn system_tar() -> PathBuf {
    match std::env::var_os("SystemRoot") {
        Some(system) if cfg!(windows) => Path::new(&system).join("System32").join("tar.exe"),
        _ => "tar".into(),
    }
}

async fn add_package(package: &Package, agent: &str, place: &Path) -> Result<Launch, String> {
    let search = search_path();
    let (Some(node), Some(npm)) = (find_program("node", &search), find_program("npm", &search))
    else {
        return Err(format!(
            "{agent} needs Node.js. Install it from nodejs.org, then try again."
        ));
    };
    tokio::fs::write(place.join(PACKAGE_FILE), r#"{"private":true}"#)
        .await
        .map_err(|err| err.to_string())?;
    let mut command = quiet(&npm);
    command
        .args(["install", "--no-audit", "--no-fund", "--loglevel=error"])
        .arg(&package.name)
        .current_dir(place)
        .env("PATH", &search);
    finish(&mut command, "npm could not install it").await?;
    let script = entry_script(place, &package.name)?;
    let mut args = vec![script.to_string_lossy().into_owned()];
    args.extend(package.args.iter().cloned());
    Ok(Launch {
        program: node,
        args,
        env: package.env.clone(),
    })
}

pub fn entry_script(place: &Path, package: &str) -> Result<PathBuf, String> {
    let name = without_version(package);
    let folder = place.join("node_modules").join(name);
    let missing = || format!("{name} has nothing to run");
    let text = std::fs::read_to_string(folder.join(PACKAGE_FILE)).map_err(|err| err.to_string())?;
    let details: Value = serde_json::from_str(&text).map_err(|err| err.to_string())?;
    let short = name.rsplit('/').next().unwrap_or(name);
    let script = match details.get("bin") {
        Some(Value::String(script)) => Some(script.as_str()),
        Some(Value::Object(scripts)) => scripts
            .get(short)
            .or_else(|| scripts.values().next())
            .and_then(Value::as_str),
        _ => None,
    }
    .ok_or_else(missing)?;
    let path = folder.join(script.trim_start_matches("./"));
    path.is_file().then_some(path).ok_or_else(missing)
}

fn without_version(package: &str) -> &str {
    match package.rfind('@') {
        Some(at) if at > 0 => &package[..at],
        _ => package,
    }
}

fn quiet(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command.stdin(Stdio::null()).kill_on_drop(true);
    command
}

async fn finish(command: &mut Command, failure: &str) -> Result<(), String> {
    let output = tokio::time::timeout(INSTALL_LIMIT, command.output())
        .await
        .map_err(|_| format!("{failure}: it took too long"))?
        .map_err(|err| format!("{failure}: {err}"))?;
    if output.status.success() {
        return Ok(());
    }
    let reason: String = String::from_utf8_lossy(&output.stderr)
        .trim()
        .chars()
        .take(KEPT_REASON)
        .collect();
    Err(format!("{failure}: {reason}"))
}

#[cfg(unix)]
fn make_runnable(program: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let runnable = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(program, runnable).map_err(|err| err.to_string())
}

#[cfg(not(unix))]
fn make_runnable(_: &Path) -> Result<(), String> {
    Ok(())
}
