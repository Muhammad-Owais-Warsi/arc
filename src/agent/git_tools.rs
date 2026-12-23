use std::path::Path;

use gpui_kit::*;
use serde_json::{Value, json};

use super::bridge::{Reply, confirm};
use super::panel_model::AgentPanel;
use super::redact::request_for_agent;
use super::tools::{GitBranch, GitCommit, GitDiff, GitPaths, GitPush};
use crate::fs;
use crate::git::changes::{Changes, Entry, Section};
use crate::git::diff::{between, counts, unified};
use crate::git::repo::Repo;

const FOLDER_AUTH_FILE: &str = ".folder.json";
const RECENT_COMMITS: usize = 5;
const SHORT_SHA: usize = 7;

pub(super) async fn git_status(cx: &mut AsyncWindowContext) -> Reply {
    let repo = repo()?;
    let snapshot = cx.background_spawn(async move { repo.snapshot() }).await?;
    let branch = &snapshot.changes.branch;
    let changes: Vec<Value> = snapshot.changes.entries.iter().map(change).collect();
    let commits: Vec<Value> = snapshot
        .history
        .iter()
        .take(RECENT_COMMITS)
        .map(|commit| json!({ "sha": short(&commit.sha), "subject": commit.subject, "author": commit.author }))
        .collect();
    Ok(json!({
        "branch": branch.name,
        "no_commits_yet": branch.unborn,
        "remote_branch": branch.upstream,
        "has_remote": snapshot.has_remote,
        "ahead": branch.ahead,
        "behind": branch.behind,
        "branches": snapshot.branches.iter().map(|branch| &branch.name).collect::<Vec<_>>(),
        "changes": changes,
        "recent_commits": commits,
    })
    .to_string())
}

pub(super) async fn git_diff(diff: GitDiff, cx: &mut AsyncWindowContext) -> Reply {
    let path = diff.path.trim().trim_start_matches("./").replace('\\', "/");
    if path.rsplit('/').next() == Some(FOLDER_AUTH_FILE) {
        return Err("Arc doesn't show folder auth files. Use folder_auth to read a folder's auth".into());
    }
    let repo = repo()?;
    cx.background_spawn(async move { described_diff(&repo, &path) }).await
}

pub(super) async fn git_stage(paths: GitPaths, cx: &mut AsyncWindowContext) -> Reply {
    let repo = repo()?;
    cx.background_spawn(async move {
        match paths.paths {
            Some(paths) => repo.stage(&paths).map(|_| format!("Staged {}", paths.join(", "))),
            None => repo.stage_all().map(|_| "Staged every change".to_string()),
        }
    })
    .await
}

pub(super) async fn git_unstage(paths: GitPaths, cx: &mut AsyncWindowContext) -> Reply {
    let repo = repo()?;
    cx.background_spawn(async move {
        let unborn = repo.changes()?.branch.unborn;
        match paths.paths {
            Some(paths) => repo.unstage(&paths, unborn).map(|_| format!("Unstaged {}", paths.join(", "))),
            None => repo.unstage_all(unborn).map(|_| "Unstaged every change".to_string()),
        }
    })
    .await
}

pub(super) async fn git_commit(commit: GitCommit, cx: &mut AsyncWindowContext) -> Reply {
    let message = commit.message.trim().to_string();
    if message.is_empty() {
        return Err("A commit needs a message".into());
    }
    let amend = commit.amend.unwrap_or(false);
    let repo = repo()?;
    cx.background_spawn(async move {
        let changes = repo.changes()?;
        if changes.has_conflicts() {
            return Err("Resolve the conflicts before committing".to_string());
        }
        let scope = changes.commit_scope();
        if scope.is_none() && !amend {
            return Err("There is nothing to commit. New files must be staged with git_stage first".to_string());
        }
        repo.commit(&message, scope, amend)?;
        let sha = repo.history().first().map(|commit| short(&commit.sha)).unwrap_or_default();
        Ok(format!("{} {sha}: {message}", if amend { "Amended" } else { "Committed" }))
    })
    .await
}

pub(super) async fn git_branch(branch: GitBranch, cx: &mut AsyncWindowContext) -> Reply {
    let name = branch.name.split_whitespace().collect::<Vec<_>>().join("-");
    if name.is_empty() {
        return Err("A branch needs a name".into());
    }
    let create = branch.create.unwrap_or(false);
    let repo = repo()?;
    cx.background_spawn(async move {
        match create {
            true => repo.create_branch(&name).map(|_| format!("Created {name} and switched to it")),
            false => repo.switch(&name).map(|_| format!("Switched to {name}")),
        }
    })
    .await
}

pub(super) async fn git_fetch(cx: &mut AsyncWindowContext) -> Reply {
    let repo = repo()?;
    cx.background_spawn(async move {
        repo.fetch()?;
        let branch = repo.changes()?.branch;
        Ok(format!("Fetched. {} behind and {} ahead of the remote", branch.behind, branch.ahead))
    })
    .await
}

pub(super) async fn git_pull(cx: &mut AsyncWindowContext) -> Reply {
    let repo = repo()?;
    cx.background_spawn(async move { repo.pull().map(|_| "Pulled the remote's commits".to_string()) }).await
}

pub(super) async fn git_push(
    panel: &WeakEntity<AgentPanel>,
    push: GitPush,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let force = push.force.unwrap_or(false);
    let repo = repo()?;
    let reading = repo.clone();
    let snapshot = cx.background_spawn(async move { reading.snapshot() }).await?;
    let branch = snapshot.changes.branch;
    let Some(name) = branch.name.clone().filter(|_| !branch.unborn) else {
        return Err("There is no branch with commits to push".into());
    };
    let publishing = branch.upstream.is_none();
    if publishing && !snapshot.has_remote {
        return Err("This repository has no remote yet. The user can add one with Publish in the Git panel".into());
    }
    let (title, detail) = match (force, publishing) {
        (true, _) => (
            format!("Force push {name}?"),
            "The remote branch is replaced with this one. Git refuses if someone else pushed since the last fetch.".to_string(),
        ),
        (false, true) => (format!("Publish {name}?"), "The branch and its commits go to the remote.".to_string()),
        (false, false) => (
            format!("Push {name}?"),
            format!("{} commit{} go to the remote.", branch.ahead, if branch.ahead == 1 { "" } else { "s" }),
        ),
    };
    confirm(panel, title, detail, cx).await?;
    cx.background_spawn(async move {
        match (force, publishing) {
            (true, _) => repo.force_push().map(|_| format!("Force pushed {name}")),
            (false, true) => repo.publish(&name).map(|_| format!("Published {name}")),
            (false, false) => repo.push().map(|_| format!("Pushed {name}")),
        }
    })
    .await
}

fn repo() -> Result<Repo, String> {
    let (_, folder) = fs::workspace::read().ok_or("No workspace is open")?;
    Repo::open(Path::new(&folder)).ok_or_else(|| {
        "The workspace isn't a git repository. The user can make it one with Initialize Repository in the Git panel".into()
    })
}

fn change(entry: &Entry) -> Value {
    let section = match entry.section {
        Section::Conflict => "conflict",
        Section::Tracked => "tracked",
        Section::Untracked => "new",
    };
    json!({
        "path": entry.path,
        "section": section,
        "change": format!("{:?}", entry.kind()).to_lowercase(),
        "staged": format!("{:?}", entry.staging()).to_lowercase(),
        "added_lines": entry.lines.added,
        "removed_lines": entry.lines.removed,
    })
}

fn described_diff(repo: &Repo, path: &str) -> Reply {
    let changes: Changes = repo.changes()?;
    let entry = changes
        .entries
        .iter()
        .find(|entry| entry.path == path)
        .ok_or_else(|| format!("{path} has no changes. git_status lists the changed files"))?;
    let before = match entry.section == Section::Untracked || changes.branch.unborn {
        true => String::new(),
        false => repo.committed(path).unwrap_or_default(),
    };
    let after = std::fs::read_to_string(repo.root().join(path)).unwrap_or_default();
    let counted = json!({ "path": path, "added_lines": entry.lines.added, "removed_lines": entry.lines.removed });
    let (Some(before), Some(after)) = (for_agent(&before), for_agent(&after)) else {
        let mut reply = counted;
        reply["note"] = json!("Only line counts are shown for files that are not requests");
        return Ok(reply.to_string());
    };
    let Some(hunks) = between(&before, &after) else {
        let mut reply = counted;
        reply["note"] = json!("The file is too long to compare");
        return Ok(reply.to_string());
    };
    let (added, removed) = counts(&hunks);
    Ok(json!({
        "path": path,
        "added_lines": added,
        "removed_lines": removed,
        "diff": unified(&hunks),
        "note": "Secret values are hidden, and the request is shown as formatted JSON",
    })
    .to_string())
}

fn for_agent(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return Some(String::new());
    }
    let request: Value = serde_json::from_str(text).ok()?;
    let is_request = request.get("url").is_some() || request.get("method").is_some();
    is_request
        .then(|| serde_json::to_string_pretty(&request_for_agent(request)).ok())
        .flatten()
}

fn short(sha: &str) -> String {
    sha.chars().take(SHORT_SHA).collect()
}
