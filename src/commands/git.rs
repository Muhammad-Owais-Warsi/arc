use gpui_kit::*;

use crate::actions::git::{
    Branch, Commit, CopyBranchName, Fetch, ForcePush, Init, Pull, PullRebase, Push,
    RestoreTrackedFiles, StageAll, StashAll, StashPop, TrashUntrackedFiles, Uncommit, UnstageAll,
};
use crate::git_panel::{GitPanel, PickerSpot, Place};

type Run = fn(&mut GitPanel, &mut Window, &mut Context<GitPanel>);

pub fn bind<E: InteractiveElement>(root: E, panel: &Entity<GitPanel>, cx: &App) -> E {
    let git = panel.read(cx);
    match git.place() {
        Place::NotARepo => on::<Init, E>(root, panel, |git, _, cx| git.init_repository(cx)),
        Place::Repo => {
            let remote = git.has_remote();
            let changes = !git.changes().entries.is_empty();
            let root = on::<Branch, E>(root, panel, |git, window, cx| {
                git.place_branch_picker(Some(PickerSpot::TitleBar), window, cx)
            });
            let root = when::<Commit, E>(root, git.can_commit(cx), panel, |git, window, cx| {
                git.commit(window, cx)
            });
            let root = when::<StageAll, E>(root, changes, panel, |git, _, cx| git.stage_all(cx));
            let root = when::<UnstageAll, E>(root, changes, panel, |git, _, cx| git.unstage_all(cx));
            let root = when::<StashAll, E>(root, changes, panel, |git, _, cx| git.stash(true, cx));
            let root = when::<RestoreTrackedFiles, E>(root, changes, panel, |git, window, cx| {
                git.ask_discard_tracked(window, cx)
            });
            let root = when::<TrashUntrackedFiles, E>(root, changes, panel, |git, window, cx| {
                git.ask_trash_new(window, cx)
            });
            let root = when::<StashPop, E>(root, git.has_stash(), panel, |git, _, cx| git.stash_pop(cx));
            let root = when::<Uncommit, E>(root, git.has_commits(), panel, |git, window, cx| {
                git.uncommit(window, cx)
            });
            let root = when::<Fetch, E>(root, remote, panel, |git, _, cx| git.fetch(cx));
            let root = when::<Pull, E>(root, remote, panel, |git, _, cx| git.pull(cx));
            let root = when::<PullRebase, E>(root, remote, panel, |git, _, cx| git.pull_rebase(cx));
            let root = when::<Push, E>(root, remote, panel, |git, _, cx| git.push(cx));
            let root = when::<ForcePush, E>(root, remote, panel, |git, window, cx| {
                git.ask_force_push(window, cx)
            });
            match git.branch_name() {
                Some(name) => root.on_action(move |_: &CopyBranchName, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(name.to_string()))
                }),
                None => root,
            }
        }
        Place::NoWorkspace | Place::Loading => root,
    }
}

fn when<A: Action, E: InteractiveElement>(root: E, shown: bool, panel: &Entity<GitPanel>, run: Run) -> E {
    if shown { on::<A, E>(root, panel, run) } else { root }
}

fn on<A: Action, E: InteractiveElement>(root: E, panel: &Entity<GitPanel>, run: Run) -> E {
    let panel = panel.downgrade();
    root.on_action(move |_: &A, window, cx| {
        let _ = panel.update(cx, |git, cx| run(git, window, cx));
    })
}
