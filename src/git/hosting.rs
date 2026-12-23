#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    GitHub,
    GitLab,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hosting {
    pub host: Host,
    pub page: String,
}

impl Hosting {
    pub fn from_remote(remote: &str) -> Option<Self> {
        let (domain, path) = split_remote(remote.trim())?;
        let host = match domain.to_ascii_lowercase().as_str() {
            "github.com" => Host::GitHub,
            "gitlab.com" => Host::GitLab,
            _ => return None,
        };
        let path = path.trim_matches('/').trim_end_matches(".git").trim_matches('/');
        let mut parts = path.split('/');
        let (Some(owner), Some(_)) = (parts.next(), parts.next()) else {
            return None;
        };
        if owner.is_empty() || path.contains(char::is_whitespace) {
            return None;
        }
        Some(Self { host, page: format!("https://{}/{path}", domain.to_ascii_lowercase()) })
    }

    pub fn name(&self) -> &'static str {
        match self.host {
            Host::GitHub => "GitHub",
            Host::GitLab => "GitLab",
        }
    }

    pub fn branch(&self, branch: &str) -> String {
        match self.host {
            Host::GitHub => format!("{}/tree/{}", self.page, escape(branch)),
            Host::GitLab => format!("{}/-/tree/{}", self.page, escape(branch)),
        }
    }

    pub fn commit(&self, sha: &str) -> String {
        match self.host {
            Host::GitHub => format!("{}/commit/{sha}", self.page),
            Host::GitLab => format!("{}/-/commit/{sha}", self.page),
        }
    }

    pub fn new_pull_request(&self, branch: &str) -> String {
        match self.host {
            Host::GitHub => format!("{}/compare/{}?expand=1", self.page, escape(branch)),
            Host::GitLab => format!(
                "{}/-/merge_requests/new?merge_request%5Bsource_branch%5D={}",
                self.page,
                escape(branch)
            ),
        }
    }

    pub fn pull_request_label(&self) -> &'static str {
        match self.host {
            Host::GitHub => "Create Pull Request",
            Host::GitLab => "Create Merge Request",
        }
    }
}

fn split_remote(remote: &str) -> Option<(&str, &str)> {
    if let Some((_, rest)) = remote.split_once("://") {
        let rest = rest.rsplit_once('@').map_or(rest, |(_, after)| after);
        let (authority, path) = rest.split_once('/')?;
        let domain = authority.split(':').next()?;
        return Some((domain, path));
    }
    let (user_and_domain, path) = remote.split_once(':')?;
    let domain = user_and_domain.rsplit_once('@').map_or(user_and_domain, |(_, domain)| domain);
    Some((domain, path))
}

fn escape(branch: &str) -> String {
    branch
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
