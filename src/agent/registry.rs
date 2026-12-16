use std::collections::BTreeMap;
use std::path::{Component, Path};

use serde::Deserialize;

pub const REGISTRY_URL: &str =
    "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json";
const UNSUPPORTED: &str = "Not supported on this platform";
const NEEDS_UV: &str = "Needs uv, which Arc can't install from yet";

const REPLACED: &[&str] = &["opencode-v2"];

pub type Variables = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub archive: String,
    pub program: String,
    pub args: Vec<String>,
    pub env: Variables,
    pub checksum: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub name: String,
    pub args: Vec<String>,
    pub env: Variables,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Download(Download),
    Package(Package),
    Unavailable(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub repository: Option<String>,
    pub website: Option<String>,
    pub license: Option<String>,
    pub icon: Option<String>,
    pub source: Source,
}

impl Listing {
    pub fn matches(&self, needle: &str) -> bool {
        let needle = needle.trim().to_lowercase();
        [&self.id, &self.name, &self.description]
            .into_iter()
            .any(|field| field.to_lowercase().contains(&needle))
    }

    pub fn summary(&self, standing: &str) -> String {
        let Self { id, name, description, .. } = self;
        format!("{id} ({name}, {standing}): {description}")
    }

    pub fn origin(&self) -> String {
        match &self.source {
            Source::Download(download) => format!("Downloads {}", download.archive),
            Source::Package(package) => format!("Installs {} from npm", package.name),
            Source::Unavailable(reason) => reason.to_string(),
        }
    }
}

#[derive(Deserialize)]
struct Registry {
    agents: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    description: String,
    repository: Option<String>,
    website: Option<String>,
    license_url: Option<String>,
    icon: Option<String>,
    distribution: Distribution,
}

#[derive(Deserialize)]
struct Distribution {
    #[serde(default)]
    binary: BTreeMap<String, Binary>,
    npx: Option<Npx>,
    uvx: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Binary {
    archive: String,
    cmd: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: Variables,
    sha256: Option<String>,
}

#[derive(Deserialize)]
struct Npx {
    package: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: Variables,
}

pub fn parse(text: &str, platform: &str) -> Result<Vec<Listing>, String> {
    let registry: Registry = serde_json::from_str(text).map_err(|err| err.to_string())?;
    let mut listings: Vec<Listing> = registry
        .agents
        .into_iter()
        .filter_map(|agent| serde_json::from_value::<Entry>(agent).ok())
        .filter(|entry| !REPLACED.contains(&entry.id.as_str()))
        .filter(|entry| is_folder_name(&entry.id) && is_folder_name(&entry.version))
        .map(|entry| listing(entry, platform))
        .collect();
    listings.sort_by_key(|listing| listing.name.to_lowercase());
    Ok(listings)
}

pub fn platform() -> String {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{system}-{}", std::env::consts::ARCH)
}

pub fn is_folder_name(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('.')
        && !text.ends_with('.')
        && text
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "-_.+".contains(letter))
}

fn listing(entry: Entry, platform: &str) -> Listing {
    let Entry {
        id,
        name,
        version,
        description,
        repository,
        website,
        license_url,
        icon,
        distribution,
    } = entry;
    Listing {
        id,
        name,
        version,
        description,
        repository: repository.filter(|link| is_web(link)),
        website: website.filter(|link| is_web(link)),
        license: license_url.filter(|link| is_web(link)),
        icon: icon.filter(|link| is_web(link)),
        source: source(distribution, platform),
    }
}

fn source(distribution: Distribution, platform: &str) -> Source {
    let Distribution {
        mut binary,
        npx,
        uvx,
    } = distribution;
    if let Some(download) = binary.remove(platform).and_then(download) {
        return Source::Download(download);
    }
    match npx {
        Some(npx) if is_package(&npx.package) => Source::Package(Package {
            name: npx.package,
            args: npx.args,
            env: npx.env,
        }),
        _ if uvx.is_some() => Source::Unavailable(NEEDS_UV),
        _ => Source::Unavailable(UNSUPPORTED),
    }
}

fn download(binary: Binary) -> Option<Download> {
    let program = inside(&binary.cmd)?;
    is_web(&binary.archive).then_some(Download {
        archive: binary.archive,
        program,
        args: binary.args,
        env: binary.env,
        checksum: binary.sha256.map(|checksum| checksum.to_lowercase()),
    })
}

fn inside(program: &str) -> Option<String> {
    let program = program.replace('\\', "/");
    let program = program.strip_prefix("./").unwrap_or(&program);
    let stays_inside = !program.is_empty()
        && !program.contains(':')
        && Path::new(program)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    stays_inside.then(|| program.to_string())
}

fn is_web(link: &str) -> bool {
    link.starts_with("https://")
}

fn is_package(name: &str) -> bool {
    name.starts_with(|first: char| first == '@' || first.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "@/-_.+".contains(letter))
}
