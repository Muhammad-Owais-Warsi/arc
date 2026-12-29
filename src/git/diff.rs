#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Same,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub mark: Mark,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub lines: Vec<Line>,
}

pub fn new_file_patch(path: &str, text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(|line| line.trim_end_matches('\r')).collect();
    let mut patch = format!("diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n");
    if !lines.is_empty() {
        patch.push_str(&format!("@@ -0,0 +1,{} @@\n", lines.len()));
        for line in lines {
            patch.push('+');
            patch.push_str(line);
            patch.push('\n');
        }
    }
    patch
}

pub fn counts(hunks: &[Hunk]) -> (u32, u32) {
    hunks.iter().flat_map(|hunk| &hunk.lines).fold((0, 0), |(added, removed), line| match line.mark {
        Mark::Added => (added + 1, removed),
        Mark::Removed => (added, removed + 1),
        Mark::Same => (added, removed),
    })
}

const LARGEST_COMPARED: usize = 4000;
const CONTEXT: usize = 3;

pub fn between(old: &str, new: &str) -> Option<Vec<Hunk>> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    if old.len().max(new.len()) > LARGEST_COMPARED {
        return None;
    }
    Some(group(&aligned(&old, &new)))
}

fn aligned(old: &[&str], new: &[&str]) -> Vec<Line> {
    let mut longest = vec![vec![0u32; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            longest[i][j] = if old[i] == new[j] {
                longest[i + 1][j + 1] + 1
            } else {
                longest[i + 1][j].max(longest[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut lines = Vec::new();
    let line = |mark, old: Option<usize>, new: Option<usize>, text: &str| Line {
        mark,
        old: old.map(|at| at as u32 + 1),
        new: new.map(|at| at as u32 + 1),
        text: text.to_string(),
    };
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            lines.push(line(Mark::Same, Some(i), Some(j), old[i]));
            (i, j) = (i + 1, j + 1);
        } else if i < old.len() && (j == new.len() || longest[i + 1][j] >= longest[i][j + 1]) {
            lines.push(line(Mark::Removed, Some(i), None, old[i]));
            i += 1;
        } else {
            lines.push(line(Mark::Added, None, Some(j), new[j]));
            j += 1;
        }
    }
    lines
}

fn group(lines: &[Line]) -> Vec<Hunk> {
    let changed: Vec<usize> = (0..lines.len()).filter(|&at| lines[at].mark != Mark::Same).collect();
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut end = 0;
    for &at in &changed {
        let start = at.saturating_sub(CONTEXT);
        let stop = (at + CONTEXT + 1).min(lines.len());
        match hunks.last_mut() {
            Some(hunk) if start <= end => hunk.lines.extend_from_slice(&lines[end..stop.max(end)]),
            _ => hunks.push(Hunk { lines: lines[start..stop].to_vec() }),
        }
        end = end.max(stop);
    }
    hunks
}

pub fn counted(hunks: &[Hunk]) -> String {
    let mut text = String::new();
    for hunk in hunks {
        let start = |pick: fn(&Line) -> Option<u32>| hunk.lines.iter().find_map(pick).unwrap_or(0);
        let count = |skipped: Mark| hunk.lines.iter().filter(|line| line.mark != skipped).count();
        text.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            start(|line| line.old),
            count(Mark::Added),
            start(|line| line.new),
            count(Mark::Removed)
        ));
        for line in &hunk.lines {
            let sign = match line.mark {
                Mark::Same => ' ',
                Mark::Added => '+',
                Mark::Removed => '-',
            };
            text.push(sign);
            text.push_str(&line.text);
            text.push('\n');
        }
    }
    text
}

pub fn unified(hunks: &[Hunk]) -> String {
    let mut text = String::new();
    for hunk in hunks {
        let first = |pick: fn(&Line) -> Option<u32>| hunk.lines.iter().find_map(pick).unwrap_or(0);
        text.push_str(&format!("@@ -{} +{} @@\n", first(|line| line.old), first(|line| line.new)));
        for line in &hunk.lines {
            let sign = match line.mark {
                Mark::Same => ' ',
                Mark::Added => '+',
                Mark::Removed => '-',
            };
            text.push(sign);
            text.push_str(&line.text);
            text.push('\n');
        }
    }
    text
}
