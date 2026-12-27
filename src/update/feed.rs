use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::Deserialize;

use super::version::Version;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Feed {
    releases: Vec<Release>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Release {
    pub version: Version,
    pub date: NaiveDate,
    #[serde(default)]
    pub new: Vec<String>,
    #[serde(default)]
    pub better: Vec<String>,
    #[serde(default)]
    pub fixed: Vec<String>,
    #[serde(default)]
    pub thanks: Vec<String>,
    #[serde(default)]
    downloads: BTreeMap<String, Package>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Package {
    pub url: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub version: Version,
    pub package: Package,
}

impl Feed {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut feed: Self = serde_json::from_str(text).map_err(|err| err.to_string())?;
        feed.releases.sort_by_key(|release| std::cmp::Reverse(release.version));
        Ok(feed)
    }

    pub fn releases(&self) -> &[Release] {
        &self.releases
    }

    pub fn update_for(&self, platform: &str, current: Version) -> Option<Update> {
        self.releases
            .iter()
            .take_while(|release| release.version > current)
            .find_map(|release| {
                Some(Update {
                    version: release.version,
                    package: release.downloads.get(platform)?.clone(),
                })
            })
    }
}

impl Release {
    pub fn notes(&self) -> impl Iterator<Item = (&'static str, &[String])> {
        [
            ("New", &self.new[..]),
            ("Better", &self.better[..]),
            ("Fixed", &self.fixed[..]),
        ]
        .into_iter()
        .filter(|(_, notes)| !notes.is_empty())
    }
}

pub fn profile_link(login: &str) -> String {
    format!("https://github.com/{login}")
}

pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}
