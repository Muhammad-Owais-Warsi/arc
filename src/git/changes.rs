use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Added,
    Modified,
    Deleted,
    Renamed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    Conflict,
    Tracked,
    Untracked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Staging {
    Staged,
    Unstaged,
    Partly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    pub added: u32,
    pub removed: u32,
}

impl Lines {
    pub fn plus(self, other: Lines) -> Lines {
        Lines {
            added: self.added + other.added,
            removed: self.removed + other.removed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    On,
    Off,
    Mixed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub section: Section,
    pub staged: Option<Kind>,
    pub unstaged: Option<Kind>,
    pub lines: Lines,
}

impl Entry {
    pub fn staging(&self) -> Staging {
        match (self.staged.is_some(), self.unstaged.is_some()) {
            (true, false) => Staging::Staged,
            (true, true) => Staging::Partly,
            _ => Staging::Unstaged,
        }
    }

    pub fn kind(&self) -> Kind {
        match self.section {
            Section::Untracked => Kind::Added,
            _ => self.unstaged.or(self.staged).unwrap_or(Kind::Modified),
        }
    }

    pub fn tick(&self) -> Tick {
        match self.staging() {
            Staging::Staged => Tick::On,
            Staging::Unstaged => Tick::Off,
            Staging::Partly => Tick::Mixed,
        }
    }

    pub fn stage(&mut self) {
        self.staged = Some(match self.section {
            Section::Untracked => Kind::Added,
            _ => self.kind(),
        });
        self.unstaged = None;
    }

    pub fn unstage(&mut self) {
        if self.section == Section::Untracked {
            self.staged = None;
            return;
        }
        self.unstaged = Some(self.kind());
        self.staged = None;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Branch {
    pub name: Option<String>,
    pub unborn: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sync {
    Publish,
    Fetch,
    Pull(u32),
    Push(u32),
}

impl Branch {
    pub fn sync(&self) -> Option<Sync> {
        if self.name.is_none() || self.unborn {
            return None;
        }
        Some(match self.upstream {
            None => Sync::Publish,
            Some(_) if self.behind > 0 => Sync::Pull(self.behind),
            Some(_) if self.ahead > 0 => Sync::Push(self.ahead),
            Some(_) => Sync::Fetch,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitScope {
    Staged(usize),
    Tracked(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub branch: Branch,
    pub entries: Vec<Entry>,
}

impl Changes {
    pub fn parse(output: &str) -> Self {
        let mut changes = Self::default();
        let mut records = output.split('\0').filter(|record| !record.is_empty());
        while let Some(record) = records.next() {
            if let Some(header) = record.strip_prefix("# ") {
                changes.branch.read_header(header);
                continue;
            }
            let (tag, rest) = record.split_at_checked(2).unwrap_or((record, ""));
            match tag {
                "1 " => changes.entries.extend(tracked(rest, 7)),
                "2 " => {
                    changes.entries.extend(tracked(rest, 8));
                    records.next();
                }
                "u " => changes.entries.extend(conflicted(rest)),
                "? " => changes.entries.push(Entry {
                    path: rest.to_string(),
                    section: Section::Untracked,
                    staged: None,
                    unstaged: None,
                    lines: Lines::default(),
                }),
                _ => {}
            }
        }
        changes.entries.sort_by(|a, b| (a.section, &a.path).cmp(&(b.section, &b.path)));
        changes
    }

    pub fn count_lines(&mut self, staged: &HashMap<String, Lines>, unstaged: &HashMap<String, Lines>) {
        for entry in &mut self.entries {
            let zero = Lines::default();
            let lines = staged.get(&entry.path).copied().unwrap_or(zero);
            entry.lines = lines.plus(unstaged.get(&entry.path).copied().unwrap_or(zero));
        }
    }

    pub fn total_lines(&self) -> Lines {
        self.entries.iter().fold(Lines::default(), |sum, entry| sum.plus(entry.lines))
    }

    pub fn in_section(&self, section: Section) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |entry| entry.section == section)
    }

    pub fn has_conflicts(&self) -> bool {
        self.in_section(Section::Conflict).next().is_some()
    }

    pub fn all_staged(&self) -> bool {
        !self.entries.is_empty() && self.entries.iter().all(|entry| entry.staging() == Staging::Staged)
    }

    pub fn commit_scope(&self) -> Option<CommitScope> {
        if self.has_conflicts() {
            return None;
        }
        let staged = self.entries.iter().filter(|entry| entry.staged.is_some()).count();
        if staged > 0 {
            return Some(CommitScope::Staged(staged));
        }
        let tracked = self.in_section(Section::Tracked).count();
        (tracked > 0).then_some(CommitScope::Tracked(tracked))
    }
}

impl Branch {
    fn read_header(&mut self, header: &str) {
        let Some((key, value)) = header.split_once(' ') else {
            return;
        };
        match key {
            "branch.oid" => self.unborn = value == "(initial)",
            "branch.head" => self.name = (value != "(detached)").then(|| value.to_string()),
            "branch.upstream" => self.upstream = Some(value.to_string()),
            "branch.ab" => {
                let mut counts = value.split(' ');
                self.ahead = count(counts.next(), '+');
                self.behind = count(counts.next(), '-');
            }
            _ => {}
        }
    }
}

fn count(part: Option<&str>, sign: char) -> u32 {
    part.and_then(|part| part.strip_prefix(sign))
        .and_then(|number| number.parse().ok())
        .unwrap_or(0)
}

fn tracked(rest: &str, fields_before_path: usize) -> Option<Entry> {
    let mut fields = rest.splitn(fields_before_path + 1, ' ');
    let code = fields.next()?;
    let path = fields.nth(fields_before_path - 1)?;
    let mut letters = code.chars();
    Some(Entry {
        path: path.to_string(),
        section: Section::Tracked,
        staged: kind(letters.next()?),
        unstaged: kind(letters.next()?),
        lines: Lines::default(),
    })
}

fn conflicted(rest: &str) -> Option<Entry> {
    let path = rest.splitn(10, ' ').nth(9)?;
    Some(Entry {
        path: path.to_string(),
        section: Section::Conflict,
        staged: None,
        unstaged: Some(Kind::Modified),
        lines: Lines::default(),
    })
}

fn kind(letter: char) -> Option<Kind> {
    match letter {
        'A' => Some(Kind::Added),
        'M' | 'T' => Some(Kind::Modified),
        'D' => Some(Kind::Deleted),
        'R' | 'C' => Some(Kind::Renamed),
        _ => None,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalBranch {
    pub name: String,
    pub current: bool,
    pub author: String,
    pub when: String,
    pub subject: String,
}

pub const BRANCH_FORMAT: &str =
    "--format=%(HEAD)%00%(refname:short)%00%(authorname)%00%(committerdate:relative)%00%(contents:subject)";

pub fn parse_branches(output: &str) -> Vec<LocalBranch> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\0');
            let current = fields.next()? == "*";
            let name = fields.next().filter(|name| !name.is_empty())?.to_string();
            let mut next = || fields.next().unwrap_or_default().to_string();
            Some(LocalBranch { name, current, author: next(), when: next(), subject: next() })
        })
        .collect()
}

pub fn tick_of<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> Tick {
    let mut seen = None;
    for entry in entries {
        let tick = entry.tick();
        match seen {
            None => seen = Some(tick),
            Some(earlier) if earlier != tick => return Tick::Mixed,
            Some(_) => {}
        }
    }
    seen.unwrap_or(Tick::Off)
}

pub fn parse_numstat(output: &str) -> HashMap<String, Lines> {
    let mut counts = HashMap::new();
    let mut records = output.split('\0');
    while let Some(record) = records.next() {
        let mut fields = record.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let path = match path {
            "" => {
                records.next();
                records.next().unwrap_or_default()
            }
            path => path,
        };
        let lines = Lines {
            added: added.parse().unwrap_or(0),
            removed: removed.parse().unwrap_or(0),
        };
        counts.insert(path.to_string(), lines);
    }
    counts
}

pub fn line_count(text: &str) -> u32 {
    text.lines().count() as u32
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
    pub author: String,
    pub time: i64,
}

pub const LOG_FORMAT: &str = "--format=%H%x00%s%x00%an%x00%ct%x1e";

pub fn parse_log(output: &str) -> Vec<Commit> {
    output
        .split('\x1e')
        .filter_map(|record| {
            let mut fields = record.trim_start_matches(['\n', '\r']).split('\0');
            let sha = fields.next().filter(|sha| !sha.is_empty())?;
            Some(Commit {
                sha: sha.to_string(),
                subject: fields.next()?.to_string(),
                author: fields.next()?.to_string(),
                time: fields.next()?.trim().parse().ok()?,
            })
        })
        .collect()
}

pub fn ago(seconds: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    const MONTH: i64 = 30 * DAY;
    const YEAR: i64 = 365 * DAY;
    let (count, unit) = match seconds.max(0) {
        s if s < MINUTE => return "just now".into(),
        s if s < HOUR => (s / MINUTE, "minute"),
        s if s < DAY => (s / HOUR, "hour"),
        s if s < MONTH => (s / DAY, "day"),
        s if s < YEAR => (s / MONTH, "month"),
        s => (s / YEAR, "year"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

pub fn remote_url(typed: &str) -> Option<String> {
    let url = typed.trim();
    let shaped = ["https://", "http://", "ssh://", "git://", "file://"]
        .iter()
        .any(|scheme| url.starts_with(scheme) && url.len() > scheme.len())
        || url.split_once(':').is_some_and(|(host, path)| host.contains('@') && !path.is_empty());
    (shaped && !url.contains(char::is_whitespace)).then(|| url.to_string())
}
