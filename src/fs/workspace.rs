use std::fs;
use std::io;
use std::path::PathBuf;

use crate::fs::atomic;
use crate::fs::env;
pub use crate::fs::folders::config_dir;
use crate::fs::settings;

fn workspace_path() -> PathBuf {
    config_dir().join("workspace.json")
}

pub fn init() -> io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;

    fn write_if_missing(path: &std::path::Path, content: &str) -> io::Result<()> {
        if path.exists() {
            return Ok(());
        }
        atomic::write(path, content)
    }

    write_if_missing(
        &workspace_path(),
        &serde_json::to_string_pretty(&serde_json::json!({
            "active_workspace": { "name": "", "path": "" }
        }))
        .unwrap_or_else(|_| "{}".into()),
    )?;

    Ok(())
}

pub fn read() -> Option<(String, String)> {
    let data: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(workspace_path()).unwrap_or_default()).ok()?;
    let active = data.get("active_workspace")?;
    let name = active.get("name")?.as_str()?.to_string();
    let path = active.get("path")?.as_str()?.to_string();
    if name.is_empty() || path.is_empty() {
        None
    } else {
        Some((name, path))
    }
}

pub fn root() -> Option<PathBuf> {
    read().map(|(_, path)| PathBuf::from(path))
}

pub fn with_jar_cookies(mut request: crate::http::HttpRequest) -> crate::http::HttpRequest {
    let typed = request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("cookie"));
    if typed || !request.settings.send_cookies {
        return request;
    }
    let url = crate::fs::env::interpolate(&request.url);
    let header = url::Url::parse(&url)
        .ok()
        .zip(cookie_jar())
        .and_then(|(url, jar)| jar.header_for(&url));
    if let Some(header) = header {
        request.headers.push(("Cookie".into(), header));
    }
    request
}

pub fn cookie_jar() -> Option<std::sync::Arc<crate::http::cookies::CookieJar>> {
    use crate::http::cookies::{CookieJar, jar_file};
    static JARS: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<PathBuf, std::sync::Arc<CookieJar>>>,
    > = std::sync::OnceLock::new();
    let file = jar_file(&crate::fs::folders::config_dir(), &root()?);
    let mut jars = JARS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Some(
        jars.entry(file.clone())
            .or_insert_with(|| CookieJar::open(file))
            .clone(),
    )
}

pub fn with_folders(
    mut content: crate::fs::request::RequestFileContent,
    request: Option<&std::path::Path>,
) -> crate::fs::request::RequestFileContent {
    if let Some(root) = root() {
        let start = crate::fs::folder::start_folder(request, &root);
        crate::fs::folder::inherit(&mut content, &start, &root);
    }
    content
}

pub fn save(name: &str, path: &str) -> io::Result<()> {
    let content = serde_json::to_vec_pretty(&serde_json::json!({
        "active_workspace": { "name": name, "path": path }
    }))
    .map_err(io::Error::other)?;
    let result = atomic::write(&workspace_path(), content);
    env::invalidate();
    result
}

pub fn create(name: &str) -> io::Result<String> {
    let path = config_dir().join(name);
    fs::create_dir(&path)?;
    env::init_workspace(&path.to_string_lossy())?;
    Ok(path.to_string_lossy().to_string())
}
