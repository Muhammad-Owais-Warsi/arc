use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use tokio::process::Command;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::launch::{Installed, Launch, find_program, search_path};
use super::package_size::{Platform, manifests, total_size};
use super::progress::Stage;
use super::registry::{Download, Listing, Package, Source};
use crate::http::download::download;

const SILENCE_LIMIT: Duration = Duration::from_secs(60);
const INSTALL_LIMIT: Duration = Duration::from_secs(15 * 60);
const REMOVE_ATTEMPTS: usize = 10;
const REMOVE_PAUSE: Duration = Duration::from_millis(500);
const ARCHIVES: &[&str] = &[".zip", ".tar.gz", ".tgz", ".tar.bz2", ".tar.xz", ".tar"];
const MEASURE_EVERY: Duration = Duration::from_secs(1);
const WEIGH_LIMIT: Duration = Duration::from_secs(30);
const LOCK_FILE: &str = "package-lock.json";
const PACKAGE_FILE: &str = "package.json";
const KEPT_REASON: usize = 600;

pub type Report = watch::Sender<Stage>;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(SILENCE_LIMIT)
        .build()
        .map_err(|err| err.to_string())
}

pub async fn install(
    listing: Listing,
    folder: PathBuf,
    report: Report,
    stop: CancellationToken,
) -> Result<Installed, String> {
    let place = folder.join(&listing.version);
    clear(&place).await?;
    tokio::fs::create_dir_all(&place)
        .await
        .map_err(|err| err.to_string())?;
    let launch = tokio::select! {
        biased;
        _ = stop.cancelled() => Err("The install was stopped".into()),
        launch = bring(&listing, &place, &report) => launch,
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

async fn bring(listing: &Listing, place: &Path, report: &Report) -> Result<Launch, String> {
    match &listing.source {
        Source::Download(download) => unpack(download, place, report).await,
        Source::Package(package) => add_package(package, &listing.name, place, report).await,
        Source::Unavailable(reason) => Err(reason.to_string()),
    }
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

pub async fn clear_leftovers(agents: &Path, kept: &[String]) {
    let Ok(mut entries) = tokio::fs::read_dir(agents).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let is_kept = kept.iter().any(|name| entry.file_name() == name.as_str());
        if !is_kept && path.is_dir() && Installed::read(&path).is_none() {
            let _ = clear(&path).await;
        }
    }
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

async fn unpack(download: &Download, place: &Path, report: &Report) -> Result<Launch, String> {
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
    fetch(&download.archive, &target, download.checksum.as_deref(), report).await?;
    if is_archive {
        report.send_replace(Stage::Unpacking);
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

async fn fetch(
    link: &str,
    target: &Path,
    checksum: Option<&str>,
    report: &Report,
) -> Result<(), String> {
    download(&client()?, link, target, checksum, |received, total| {
        report.send_replace(Stage::Downloading { received, total });
    })
    .await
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

async fn add_package(
    package: &Package,
    agent: &str,
    place: &Path,
    report: &Report,
) -> Result<Launch, String> {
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
    let npm_install = || {
        let mut command = quiet(&npm);
        command
            .args(["install", "--no-audit", "--no-fund", "--loglevel=error"])
            .arg(&package.name)
            .current_dir(place)
            .env("PATH", &search);
        command
    };
    let total = tokio::time::timeout(WEIGH_LIMIT, weigh(npm_install(), place))
        .await
        .ok()
        .flatten();
    let mut installing = npm_install();
    tokio::select! {
        finished = finish(&mut installing, "npm could not install it") => finished?,
        _ = measure(place, total, report) => {}
    }
    let script = entry_script(place, &package.name)?;
    let mut args = vec![script.to_string_lossy().into_owned()];
    args.extend(package.args.iter().cloned());
    Ok(Launch {
        program: node,
        args,
        env: package.env.clone(),
    })
}

async fn weigh(mut npm_install: Command, place: &Path) -> Option<u64> {
    npm_install.arg("--package-lock-only");
    finish(&mut npm_install, "npm could not plan it").await.ok()?;
    let lock = tokio::fs::read_to_string(place.join(LOCK_FILE)).await.ok()?;
    total_size(&client().ok()?, manifests(&lock, &Platform::current())?).await
}

async fn measure(place: &Path, total: Option<u64>, report: &Report) {
    loop {
        tokio::time::sleep(MEASURE_EVERY).await;
        let place = place.to_path_buf();
        let received = tokio::task::spawn_blocking(move || folder_size(&place))
            .await
            .unwrap_or_default();
        report.send_replace(Stage::Downloading { received, total });
    }
}

fn folder_size(folder: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
        .map(|(path, details)| match details.is_dir() {
            true => folder_size(&path),
            false => details.len(),
        })
        .sum()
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
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

async fn finish(command: &mut Command, failure: &str) -> Result<(), String> {
    let child = command
        .spawn()
        .map_err(|err| format!("{failure}: {err}"))?;
    #[cfg(windows)]
    let _tree = child
        .raw_handle()
        .and_then(|handle| super::process_tree::ProcessTree::owning(handle).ok());
    let output = tokio::time::timeout(INSTALL_LIMIT, child.wait_with_output())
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
