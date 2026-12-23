#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub patch: String,
    pub old_start: usize,
    pub old_len: usize,
    pub new_start: usize,
    pub new_len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Old,
    New,
}

impl Change {
    pub fn first_line(&self) -> (Side, usize) {
        match self.old_len {
            0 => (Side::New, self.new_start),
            _ => (Side::Old, self.old_start),
        }
    }

    pub fn touches(&self, other: &Change) -> bool {
        self.touches_on(other, Side::New)
    }

    pub fn touches_on(&self, other: &Change, side: Side) -> bool {
        let (start, end) = self.span(side);
        let (other_start, other_end) = other.span(side);
        self.path == other.path && start < other_end && other_start < end
    }

    fn span(&self, side: Side) -> (usize, usize) {
        match side {
            Side::Old => (self.old_start, self.old_start + self.old_len.max(1)),
            Side::New => (self.new_start, self.new_start + self.new_len.max(1)),
        }
    }

    fn header_and_hunk(&self) -> (&str, &str) {
        let hunk = self.patch.find("\n@@ ").map(|at| at + 1).unwrap_or(0);
        self.patch.split_at(hunk)
    }

    pub fn covers(&self, side: Side, line: usize) -> bool {
        let (start, len) = match side {
            Side::Old => (self.old_start, self.old_len),
            Side::New => (self.new_start, self.new_len),
        };
        len > 0 && (start..start + len).contains(&line)
    }
}

pub fn joined(parts: &[Change]) -> String {
    let mut patch = String::new();
    let mut previous: Option<&str> = None;
    for part in parts {
        let (header, hunk) = part.header_and_hunk();
        if previous != Some(part.path.as_str()) {
            patch.push_str(header);
            previous = Some(part.path.as_str());
        }
        patch.push_str(hunk);
    }
    patch
}

pub fn changes(patch: &str) -> Vec<Change> {
    let mut found = Vec::new();
    let mut header: Vec<&str> = Vec::new();
    let mut path = String::new();
    let mut current: Option<(Change, Vec<&str>)> = None;
    for line in patch.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if bare.starts_with("diff --git ") {
            finish(&mut current, &header, &mut found);
            header = vec![line];
            path.clear();
        } else if let Some(range) = bare.strip_prefix("@@ ") {
            finish(&mut current, &header, &mut found);
            current = hunk_range(range).map(|(old_start, old_len, new_start, new_len)| {
                let change = Change { path: path.clone(), patch: String::new(), old_start, old_len, new_start, new_len };
                (change, vec![line])
            });
        } else if let Some((_, body)) = current.as_mut() {
            body.push(line);
        } else {
            header.push(line);
            if let Some(named) = bare.strip_prefix("+++ b/") {
                path = named.to_string();
            } else if let Some(named) = bare.strip_prefix("--- a/").filter(|_| path.is_empty()) {
                path = named.to_string();
            }
        }
    }
    finish(&mut current, &header, &mut found);
    found
}

fn finish(current: &mut Option<(Change, Vec<&str>)>, header: &[&str], found: &mut Vec<Change>) {
    if let Some((mut change, body)) = current.take() {
        change.patch = header.iter().chain(body.iter()).map(|line| with_newline(line)).collect();
        found.push(change);
    }
}

fn with_newline(line: &str) -> String {
    match line.ends_with('\n') {
        true => line.to_string(),
        false => format!("{line}\n"),
    }
}

fn hunk_range(range: &str) -> Option<(usize, usize, usize, usize)> {
    let mut parts = range.split_whitespace();
    let old = parts.next()?.strip_prefix('-')?;
    let new = parts.next()?.strip_prefix('+')?;
    let (old_start, old_len) = start_and_len(old)?;
    let (new_start, new_len) = start_and_len(new)?;
    Some((old_start, old_len, new_start, new_len))
}

fn start_and_len(part: &str) -> Option<(usize, usize)> {
    match part.split_once(',') {
        Some((start, len)) => Some((start.parse().ok()?, len.parse().ok()?)),
        None => Some((part.parse().ok()?, 1)),
    }
}
