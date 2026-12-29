use std::path::Path;

use serde::{Deserialize, Serialize};

use super::shelf::{RESPONSES, Shelved};

pub const LARGEST_KEPT_BODY: usize = 5 * 1024 * 1024;
pub const DEFAULT_KEPT: usize = 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub id: u64,
    pub sent_at: i64,
    #[serde(default)]
    pub environment: String,
    pub status_code: u16,
    pub status_text: String,
    pub duration_us: u64,
    pub size: usize,
    #[serde(default)]
    pub cut: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sizes {
    pub headers: usize,
    pub body: usize,
    pub total: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: Option<String>,
    pub path: Option<String>,
    pub expires: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub summary: Summary,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    #[serde(default)]
    pub raw_base64: Option<String>,
    #[serde(default)]
    pub cookies: Vec<Cookie>,
    pub sent: Sizes,
    pub received: Sizes,
}

impl Shelved for Summary {
    fn id(&self) -> u64 {
        self.id
    }

    fn set_id(&mut self, id: u64) {
        self.id = id;
    }

    fn started_at(&self) -> i64 {
        self.sent_at
    }
}

pub fn list(request: &Path) -> Vec<Summary> {
    RESPONSES.list(request)
}

pub fn load(request: &Path, id: u64) -> Option<Saved> {
    RESPONSES.load(request, id)
}

pub fn latest(request: &Path) -> Option<Saved> {
    let newest = list(request).into_iter().next()?;
    load(request, newest.id)
}

pub fn add(request: &Path, saved: Saved, keep: usize) -> Vec<Summary> {
    let saved = trimmed(saved);
    let summary = saved.summary.clone();
    RESPONSES.add(request, summary, keep, move |summary| Saved {
        summary: summary.clone(),
        ..saved
    })
}

pub fn clear(request: &Path) {
    RESPONSES.clear(request);
}

fn trimmed(mut saved: Saved) -> Saved {
    if saved.body.len() > LARGEST_KEPT_BODY {
        let mut end = LARGEST_KEPT_BODY;
        while !saved.body.is_char_boundary(end) {
            end -= 1;
        }
        saved.body.truncate(end);
        saved.summary.cut = true;
    }
    if saved.raw_base64.as_ref().is_some_and(|raw| raw.len() > LARGEST_KEPT_BODY / 3 * 4) {
        saved.raw_base64 = None;
        saved.summary.cut = true;
    }
    saved
}
