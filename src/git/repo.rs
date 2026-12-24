use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::changes::{BRANCH_FORMAT, Changes, Commit, CommitScope, LOG_FORMAT, Lines, LocalBranch, Section, line_count, parse_branches, parse_log, parse_numstat};
use super::diff;
use super::hunks::{self, Change, Side};
use super::hosting::Hosting;
use super::status::GitStatus;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub type Outcome = Result<(), String>;

const HISTORY_LENGTH: &str = "-200";
const LARGEST_COUNTED: u64 = 1024 * 1024;
const WHOLE_FILE: &str = "--unified=1000000";

pub struct Uncommitted {
    pub shown: String,
    pub changes: Vec<(Change, bool)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub repo: Repo,
    pub changes: Changes,
    pub branches: Vec<LocalBranch>,
    pub history: Vec<Commit>,
    pub has_stash: bool,
    pub has_remote: bool,
    pub hosting: Option<Hosting>,
    pub merged: Vec<String>,
}

pub fn read_status(folder: &Path) -> Option<GitStatus> {
    let repo = Repo::open(folder)?;
    let output = repo
        .run(&["status", "--porcelain=v1", "-z", "--untracked-files=all", "--ignored=matching"])
        .ok()?;
    Some(GitStatus::from_porcelain(&repo.root, &output))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    root: PathBuf,
}

impl Repo {
    pub fn open(folder: &Path) -> Option<Self> {
        let root = git(folder, &["rev-parse", "--show-toplevel"], None).ok()?;
        Some(Self {
            root: PathBuf::from(root.trim()),
        })
    }

    pub fn init(folder: &Path) -> Outcome {
        git(folder, &["init", "--quiet"], None)?;
        keep_out_of_git(folder).map_err(|err| err.to_string())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn snapshot(&self) -> Result<Snapshot, String> {
        Ok(Snapshot {
            repo: self.clone(),
            changes: self.changes()?,
            branches: self.branches().unwrap_or_default(),
            history: self.history(),
            has_stash: self.run(&["stash", "list"]).is_ok_and(|list| !list.trim().is_empty()),
            has_remote: self.run(&["remote"]).is_ok_and(|remotes| !remotes.trim().is_empty()),
            hosting: self.hosting(),
            merged: self.merged_branches(),
        })
    }

    pub fn changes(&self) -> Result<Changes, String> {
        let mut changes = self
            .run(&["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"])
            .map(|output| Changes::parse(&output))?;
        changes.entries.retain(|entry| !is_kept_out(&entry.path));
        let staged = self.numstat(&["diff", "--cached", "--numstat", "-z"]);
        let mut unstaged = self.numstat(&["diff", "--numstat", "-z"]);
        for entry in changes.entries.iter().filter(|entry| entry.section == Section::Untracked) {
            unstaged.insert(entry.path.clone(), self.new_file_lines(&entry.path));
        }
        changes.count_lines(&staged, &unstaged);
        Ok(changes)
    }

    fn numstat(&self, args: &[&str]) -> std::collections::HashMap<String, Lines> {
        self.run(args).map(|output| parse_numstat(&output)).unwrap_or_default()
    }

    fn new_file_lines(&self, path: &str) -> Lines {
        let file = self.root.join(path);
        let small = std::fs::metadata(&file).is_ok_and(|meta| meta.len() <= LARGEST_COUNTED);
        let text = small.then(|| std::fs::read_to_string(&file).ok()).flatten();
        Lines {
            added: text.map(|text| line_count(&text)).unwrap_or(0),
            removed: 0,
        }
    }

    pub fn history(&self) -> Vec<Commit> {
        self.run(&["log", HISTORY_LENGTH, LOG_FORMAT])
            .map(|output| parse_log(&output))
            .unwrap_or_default()
    }

    pub fn stash(&self, with_new_files: bool) -> Outcome {
        if with_new_files {
            self.done(&["stash", "push", "--include-untracked", "--quiet"])
        } else {
            self.done(&["stash", "push", "--quiet"])
        }
    }

    pub fn stash_pop(&self) -> Outcome {
        self.done(&["stash", "pop", "--quiet"])
    }

    pub fn discard_tracked(&self) -> Outcome {
        self.done(&["reset", "--hard", "--quiet"])
    }

    pub fn trash(&self, paths: &[String]) -> Outcome {
        paths
            .iter()
            .try_for_each(|path| trash::delete(self.root.join(path)).map_err(|err| err.to_string()))
    }

    pub fn pull_rebase(&self) -> Outcome {
        self.done(&["pull", "--rebase"])
    }

    pub fn force_push(&self) -> Outcome {
        self.done(&["push", "--force-with-lease"])
    }

    pub fn uncommit(&self) -> Outcome {
        if self.run(&["rev-parse", "--verify", "--quiet", "HEAD~1"]).is_ok() {
            self.done(&["reset", "--soft", "--quiet", "HEAD~1"])
        } else {
            self.done(&["update-ref", "-d", "HEAD"])
        }
    }

    pub fn branches(&self) -> Result<Vec<LocalBranch>, String> {
        let mut branches = self.run(&["for-each-ref", "--sort=-committerdate", BRANCH_FORMAT, "refs/heads"]).map(|output| parse_branches(&output))?;
        branches.sort_by_key(|branch| !branch.current);
        if !branches.iter().any(|branch| branch.current) {
            let unborn = self.run(&["symbolic-ref", "--short", "-q", "HEAD"]).ok().map(|name| name.trim().to_string());
            if let Some(name) = unborn.filter(|name| !name.is_empty()) {
                branches.insert(0, LocalBranch { name, current: true, ..LocalBranch::default() });
            }
        }
        Ok(branches)
    }

    pub fn stage(&self, paths: &[String]) -> Outcome {
        let mut kept: Vec<String> = paths.to_vec();
        kept.extend(kept_out_specs());
        self.with_paths(&["add", "--all"], &kept)
    }

    pub fn unstage(&self, paths: &[String], unborn: bool) -> Outcome {
        if unborn {
            self.with_paths(&["rm", "--cached", "-r", "--quiet"], paths)
        } else {
            self.with_paths(&["reset", "--quiet"], paths)
        }
    }

    pub fn stage_all(&self) -> Outcome {
        self.kept_in(&["add", "--all"]).map(drop)
    }

    pub fn unstage_all(&self, unborn: bool) -> Outcome {
        if unborn {
            self.done(&["rm", "--cached", "-r", "--quiet", "."])
        } else {
            self.done(&["reset", "--quiet"])
        }
    }

    pub fn commit(&self, message: &str, scope: Option<CommitScope>, amend: bool) -> Outcome {
        let mut args = vec!["commit", "--file=-"];
        if matches!(scope, Some(CommitScope::Tracked(_))) {
            args.push("--all");
        }
        if amend {
            args.push("--amend");
        }
        git(&self.root, &args, Some(message)).map(drop)
    }

    pub fn last_commit_message(&self) -> Option<String> {
        self.run(&["log", "-1", "--format=%B"])
            .ok()
            .map(|message| message.trim_end().to_string())
    }

    pub fn fetch(&self) -> Outcome {
        self.done(&["fetch", "--prune"])
    }

    pub fn pull(&self) -> Outcome {
        self.done(&["pull"])
    }

    pub fn push(&self) -> Outcome {
        self.done(&["push"])
    }

    pub fn uncommitted(&self) -> Result<Uncommitted, String> {
        let (unborn, shown, exact, unstaged, untracked, cached) = std::thread::scope(|scope| {
            let unborn = scope.spawn(|| self.run(&["rev-parse", "--verify", "--quiet", "HEAD"]).is_err());
            let shown = scope.spawn(|| self.tracked_diff(WHOLE_FILE));
            let exact = scope.spawn(|| self.tracked_diff("-U0"));
            let unstaged = scope.spawn(|| self.unstaged_diff());
            let untracked = scope.spawn(|| self.listed(&["--others", "--exclude-standard"]));
            let cached = scope.spawn(|| self.listed(&["--cached"]));
            let unborn = unborn.join().unwrap_or(false);
            (unborn, finished(shown), finished(exact), finished(unstaged), finished(untracked), finished(cached))
        });
        let (shown, exact) = match unborn {
            true => (Ok(String::new()), Ok(String::new())),
            false => (shown, exact),
        };
        let cached = if unborn { cached } else { Ok(Vec::new()) };
        let (mut shown, mut exact, unstaged) = (shown?, exact?, hunks::changes(&unstaged?));
        let untracked: std::collections::HashSet<String> = untracked?.into_iter().collect();
        for path in cached?.iter().chain(&untracked) {
            let text = std::fs::read_to_string(self.root.join(path)).unwrap_or_default();
            let patch = diff::new_file_patch(path, &text);
            shown.push_str(&patch);
            exact.push_str(&patch);
        }
        let changes = hunks::changes(&exact)
            .into_iter()
            .map(|change| {
                let staged = !untracked.contains(&change.path) && !unstaged.iter().any(|other| change.touches(other));
                (change, staged)
            })
            .collect();
        Ok(Uncommitted { shown: shown.replace("\r\n", "\n"), changes })
    }

    pub fn stage_change(&self, change: &Change) -> Result<(), String> {
        if self.is_untracked(&change.path) {
            return self.done(&["add", "--", &change.path]);
        }
        let unstaged = touching(&self.unstaged_diff()?, change, Side::New);
        self.apply(&unstaged, &["--cached"])
    }

    pub fn unstage_change(&self, change: &Change) -> Result<(), String> {
        let staged = touching(&self.staged_diff()?, change, Side::Old);
        self.apply(&staged, &["--cached", "--reverse"])
    }

    pub fn restore_change(&self, change: &Change) -> Result<(), String> {
        if self.is_untracked(&change.path) {
            return self.trash(std::slice::from_ref(&change.path));
        }
        if change.old_start == 0 && change.old_len == 0 {
            self.done(&["rm", "--cached", "--quiet", "--", &change.path])?;
            return self.trash(std::slice::from_ref(&change.path));
        }
        let unstaged = touching(&self.unstaged_diff()?, change, Side::New);
        self.apply(&unstaged, &["--reverse"])?;
        let staged = touching(&self.staged_diff()?, change, Side::Old);
        self.apply(&staged, &["--cached", "--reverse"])?;
        self.apply(&staged, &["--reverse"])
    }

    fn is_untracked(&self, path: &str) -> bool {
        self.run(&["ls-files", "--others", "--exclude-standard", "--", path]).is_ok_and(|listed| !listed.trim().is_empty())
    }

    fn apply(&self, patch: &str, how: &[&str]) -> Result<(), String> {
        if patch.is_empty() {
            return Ok(());
        }
        let mut args = vec!["apply", "--unidiff-zero", "--recount", "--whitespace=nowarn"];
        args.extend_from_slice(how);
        args.push("-");
        git(&self.root, &args, Some(patch)).map(|_| ())
    }

    fn tracked_diff(&self, context: &str) -> Result<String, String> {
        self.kept_in(&["diff", "HEAD", "--no-color", "--no-ext-diff", context])
    }

    fn unstaged_diff(&self) -> Result<String, String> {
        self.kept_in(&["diff", "--no-color", "--no-ext-diff", "-U0"])
    }

    fn staged_diff(&self) -> Result<String, String> {
        self.kept_in(&["diff", "--cached", "--no-color", "--no-ext-diff", "-U0"])
    }

    fn listed(&self, which: &[&str]) -> Result<Vec<String>, String> {
        let mut args = vec!["ls-files", "-z"];
        args.extend_from_slice(which);
        let listing = self.kept_in(&args)?;
        Ok(listing.split('\0').filter(|path| !path.is_empty()).map(str::to_string).collect())
    }

    fn kept_in(&self, command: &[&str]) -> Result<String, String> {
        let kept_out = kept_out_specs();
        let mut args = command.to_vec();
        args.extend(["--", "."]);
        args.extend(kept_out.iter().map(String::as_str));
        self.run(&args)
    }

    pub fn committed(&self, path: &str) -> Option<String> {
        self.run(&["show", &format!("HEAD:{path}")]).ok()
    }

    pub fn publish_to(&self, url: &str, branch: &str) -> Outcome {
        self.done(&["remote", "add", "origin", url])?;
        self.publish(branch)
    }

    pub fn publish(&self, branch: &str) -> Outcome {
        let remotes = self.run(&["remote"])?;
        let Some(remote) = remotes.lines().find(|line| !line.is_empty()) else {
            return Err("This repository has no remote yet. Add one with git remote add origin <url>.".into());
        };
        self.done(&["push", "--set-upstream", remote, branch])
    }

    pub fn switch(&self, branch: &str) -> Outcome {
        self.done(&["switch", branch])
    }

    pub fn delete_branch(&self, branch: &str) -> Outcome {
        self.done(&["branch", "--delete", "--force", branch])
    }

    fn hosting(&self) -> Option<Hosting> {
        let remotes = self.run(&["remote"]).ok()?;
        let remote = remotes.lines().find(|name| *name == "origin").or_else(|| remotes.lines().next())?;
        let url = self.run(&["remote", "get-url", remote]).ok()?;
        Hosting::from_remote(&url)
    }

    fn merged_branches(&self) -> Vec<String> {
        self.run(&["branch", "--merged", "--format=%(refname:short)"])
            .map(|output| output.lines().map(str::to_string).collect())
            .unwrap_or_default()
    }

    pub fn create_branch(&self, branch: &str) -> Outcome {
        if self.run(&["rev-parse", "--verify", "--quiet", "HEAD"]).is_err() {
            return Err("Make the first commit before creating another branch. Until then git has nowhere to keep it.".into());
        }
        self.done(&["switch", "--create", branch])
    }

    fn with_paths(&self, args: &[&str], paths: &[String]) -> Outcome {
        let mut all: Vec<&str> = args.to_vec();
        all.push("--");
        all.extend(paths.iter().map(String::as_str));
        self.done(&all)
    }

    fn done(&self, args: &[&str]) -> Outcome {
        self.run(args).map(drop)
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        git(&self.root, args, None)
    }
}

const KEPT_OUT: &[&str] = &[".folder.json", ".arc/environments.json"];

pub fn is_kept_out(path: &str) -> bool {
    KEPT_OUT.iter().any(|name| path == *name || path.ends_with(&format!("/{name}")))
}

fn kept_out_specs() -> Vec<String> {
    KEPT_OUT.iter().map(|name| format!(":(exclude,glob)**/{name}")).collect()
}

fn keep_out_of_git(folder: &Path) -> std::io::Result<()> {
    let file = folder.join(".gitignore");
    let existing = std::fs::read_to_string(&file).unwrap_or_default();
    let missing: Vec<&str> = KEPT_OUT
        .iter()
        .copied()
        .filter(|pattern| !existing.lines().any(|line| line.trim() == *pattern))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let mut text = existing;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for pattern in missing {
        text.push_str(pattern);
        text.push('\n');
    }
    std::fs::write(file, text)
}

fn touching(diff: &str, change: &Change, side: Side) -> String {
    let parts: Vec<Change> = hunks::changes(diff).into_iter().filter(|part| part.touches_on(change, side)).collect();
    hunks::joined(&parts)
}

fn finished<T>(handle: std::thread::ScopedJoinHandle<'_, Result<T, String>>) -> Result<T, String> {
    handle.join().unwrap_or_else(|_| Err("Git stopped unexpectedly.".into()))
}

fn git(folder: &Path, args: &[&str], input: Option<&str>) -> Result<String, String> {
    let mut command = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .arg("-C")
        .arg(folder)
        .args(["-c", "core.quotePath=false"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .envs(super::askpass::environment())
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|_| "Git isn't installed, or Arc can't find it.".to_string())?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(text.as_bytes()).map_err(|err| err.to_string())?;
    }
    let output = child.wait_with_output().map_err(|err| err.to_string())?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(if error.is_empty() { "Git didn't say what went wrong.".into() } else { error })
}
