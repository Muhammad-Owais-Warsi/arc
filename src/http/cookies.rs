use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

use cookie_store::{CookieDomain, CookieExpiration, CookieStore, RawCookie};
use reqwest::header::HeaderValue;
use url::Url;

#[derive(Clone, Debug, PartialEq)]
pub struct StoredCookie {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value: String,
    pub expires: Option<SystemTime>,
    pub secure: bool,
    pub http_only: bool,
}

pub struct CookieJar {
    file: PathBuf,
    store: Mutex<CookieStore>,
}

impl CookieJar {
    pub fn open(file: PathBuf) -> Arc<Self> {
        let store = std::fs::File::open(&file)
            .ok()
            .and_then(|opened| cookie_store::serde::json::load_all(BufReader::new(opened)).ok())
            .unwrap_or_default();
        Arc::new(Self {
            file,
            store: Mutex::new(store),
        })
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn header_for(&self, url: &Url) -> Option<String> {
        let store = self.store();
        let pairs: Vec<String> = store
            .get_request_values(url)
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        (!pairs.is_empty()).then(|| pairs.join("; "))
    }

    pub fn take(&self, set_cookies: &[String], url: &Url) {
        let mut store = self.store();
        let parsed = set_cookies
            .iter()
            .filter_map(|header| RawCookie::parse(header.clone()).ok())
            .map(RawCookie::into_owned);
        store.store_response_cookies(parsed, url);
        self.save(&store);
    }

    pub fn list(&self) -> Vec<StoredCookie> {
        let store = self.store();
        let mut cookies: Vec<StoredCookie> = store
            .iter_unexpired()
            .map(|cookie| StoredCookie {
                domain: domain_text(&cookie.domain),
                path: cookie.path.to_string(),
                name: cookie.name().to_string(),
                value: cookie.value().to_string(),
                expires: match &cookie.expires {
                    CookieExpiration::AtUtc(at) => Some(SystemTime::from(*at)),
                    CookieExpiration::SessionEnd => None,
                },
                secure: cookie.secure().unwrap_or(false),
                http_only: cookie.http_only().unwrap_or(false),
            })
            .collect();
        cookies.sort_by(|a, b| (&a.domain, &a.path, &a.name).cmp(&(&b.domain, &b.path, &b.name)));
        cookies
    }

    pub fn add(&self, site: &str, set_cookie: &str) -> Result<(), String> {
        let site = site.trim();
        if site.is_empty() {
            return Err("Enter the site the cookie is for, such as example.com".into());
        }
        let address = match site.contains("://") {
            true => site.to_string(),
            false => format!("https://{site}"),
        };
        let url = Url::parse(&address).map_err(|_| format!("{site} isn't a site address"))?;
        let cookie = RawCookie::parse(set_cookie.trim().to_string())
            .map_err(|_| "Write the cookie as name=value, optionally followed by ; Path=/ and other attributes".to_string())?;
        if cookie.name().is_empty() {
            return Err("The cookie needs a name".into());
        }
        let mut store = self.store();
        store
            .insert_raw(&cookie, &url)
            .map_err(|err| format!("Arc couldn't keep that cookie: {err}"))?;
        self.save(&store);
        Ok(())
    }

    pub fn remove(&self, domain: &str, path: &str, name: &str) -> bool {
        let mut store = self.store();
        let removed = store.remove(domain, path, name).is_some();
        if removed {
            self.save(&store);
        }
        removed
    }

    pub fn clear_domain(&self, domain: &str) -> usize {
        let doomed: Vec<StoredCookie> = self
            .list()
            .into_iter()
            .filter(|cookie| cookie.domain == domain)
            .collect();
        let mut store = self.store();
        for cookie in &doomed {
            store.remove(&cookie.domain, &cookie.path, &cookie.name);
        }
        self.save(&store);
        doomed.len()
    }

    pub fn clear(&self) {
        let mut store = self.store();
        store.clear();
        self.save(&store);
    }

    pub fn provider(self: &Arc<Self>, send: bool, save: bool) -> Arc<Provider> {
        Arc::new(Provider {
            jar: self.clone(),
            send,
            save,
        })
    }

    fn store(&self) -> MutexGuard<'_, CookieStore> {
        self.store.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn save(&self, store: &CookieStore) {
        let mut text = Vec::new();
        if cookie_store::serde::json::save_incl_expired_and_nonpersistent(store, &mut text).is_err() {
            return;
        }
        if let Some(folder) = self.file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let draft = self.file.with_extension("json.tmp");
        if std::fs::write(&draft, &text).is_ok() {
            let _ = std::fs::rename(&draft, &self.file);
        }
    }
}

pub struct Provider {
    jar: Arc<CookieJar>,
    send: bool,
    save: bool,
}

impl reqwest::cookie::CookieStore for Provider {
    fn set_cookies(&self, headers: &mut dyn Iterator<Item = &HeaderValue>, url: &Url) {
        if !self.save {
            return;
        }
        let set_cookies: Vec<String> = headers
            .filter_map(|header| header.to_str().ok())
            .map(str::to_string)
            .collect();
        if !set_cookies.is_empty() {
            self.jar.take(&set_cookies, url);
        }
    }

    fn cookies(&self, url: &Url) -> Option<HeaderValue> {
        if !self.send {
            return None;
        }
        self.jar
            .header_for(url)
            .and_then(|header| HeaderValue::from_str(&header).ok())
    }
}

pub fn jar_file(config: &Path, workspace: &Path) -> PathBuf {
    let name = workspace
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "workspace".into());
    let safe: String = name
        .chars()
        .map(|letter| match letter.is_alphanumeric() || letter == '-' || letter == '_' {
            true => letter,
            false => '_',
        })
        .collect();
    let identity = workspace.to_string_lossy().to_lowercase();
    config
        .join("cookies")
        .join(format!("{safe}-{:016x}.json", fingerprint(&identity)))
}

fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ byte as u64).wrapping_mul(0x100000001b3)
    })
}

fn domain_text(domain: &CookieDomain) -> String {
    match domain {
        CookieDomain::HostOnly(host) | CookieDomain::Suffix(host) => host.clone(),
        CookieDomain::NotPresent | CookieDomain::Empty => String::new(),
    }
}
