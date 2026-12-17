use serde_json::Value;
use tokio::task::JoinSet;

const AT_ONCE: usize = 16;

pub struct Platform {
    pub os: &'static str,
    pub cpu: &'static str,
    pub libc: &'static str,
}

impl Platform {
    pub fn current() -> Self {
        Self {
            os: match std::env::consts::OS {
                "windows" => "win32",
                "macos" => "darwin",
                other => other,
            },
            cpu: match std::env::consts::ARCH {
                "x86_64" => "x64",
                "aarch64" => "arm64",
                "x86" => "ia32",
                other => other,
            },
            libc: if cfg!(target_env = "musl") { "musl" } else { "glibc" },
        }
    }

    fn runs(&self, package: &Value) -> bool {
        let checks = [("os", self.os), ("cpu", self.cpu), ("libc", self.libc)];
        checks
            .into_iter()
            .all(|(field, current)| accepts(package.get(field), current))
    }
}

fn accepts(listed: Option<&Value>, current: &str) -> bool {
    let Some(listed) = listed.and_then(Value::as_array) else {
        return true;
    };
    let listed: Vec<&str> = listed.iter().filter_map(Value::as_str).collect();
    let is_refused = listed
        .iter()
        .any(|name| name.strip_prefix('!') == Some(current));
    let only_refuses = listed.iter().all(|name| name.starts_with('!'));
    !is_refused && (only_refuses || listed.contains(&current))
}

pub fn manifests(lock: &str, platform: &Platform) -> Option<Vec<String>> {
    let lock: Value = serde_json::from_str(lock).ok()?;
    let packages = lock.get("packages")?.as_object()?;
    let links = packages
        .values()
        .filter(|package| platform.runs(package))
        .filter_map(|package| {
            let archive = package.get("resolved")?.as_str()?;
            let version = package.get("version")?.as_str()?;
            let (home, _) = archive.split_once("/-/")?;
            home.starts_with("http").then(|| format!("{home}/{version}"))
        })
        .collect();
    Some(links)
}

pub async fn total_size(client: &reqwest::Client, manifests: Vec<String>) -> Option<u64> {
    let mut waiting = manifests.into_iter();
    let mut asking = JoinSet::new();
    let mut total = 0;
    loop {
        while asking.len() < AT_ONCE
            && let Some(link) = waiting.next()
        {
            asking.spawn(unpacked_size(client.clone(), link));
        }
        match asking.join_next().await {
            Some(size) => total += size.ok()??,
            None => return (total > 0).then_some(total),
        }
    }
}

async fn unpacked_size(client: reqwest::Client, link: String) -> Option<u64> {
    let response = client.get(link).send().await.ok()?;
    let manifest: Value = response.error_for_status().ok()?.json().await.ok()?;
    let size = manifest.pointer("/dist/unpackedSize").and_then(Value::as_u64);
    Some(size.unwrap_or_default())
}
