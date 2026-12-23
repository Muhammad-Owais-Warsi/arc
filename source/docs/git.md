# Git

Because a workspace is a folder of files, you can keep it in Git and share it. Arc's Git panel works with the Git already installed on your computer.

Press `Ctrl+Alt+G` (`Cmd+Alt+G`) to open it.

## Start a Repository

If the workspace isn't a Git repository yet, select **Initialize Repository**. Arc also adds `.folder.json` and `.arc/environments.json` to `.gitignore`.

## Changes

The **Changes** tab lists changed files as Conflicts, Tracked and Untracked. Stage or unstage each file, or use **Stage All**.

Write a message and select **Commit**. The arrow next to it offers **Commit Tracked** and **Amend Last Commit**.

The menu also has **Stash All**, **Stash Pop**, **Discard Tracked Changes** and **Trash Untracked Files**.

## The Diff View

Select **View Diff** to see every uncommitted change in one tab, **Unified** or **Split**.

Hover over a change to **Stage**, **Unstage** or **Restore** just that change. Move between changes with the arrows at the top.

## History

The **History** tab shows the last 200 commits, with links to GitHub or GitLab.

## Branches

Select the branch name, at the top of the window or at the bottom of the Git panel. Pick a branch to switch to it, or type a new name to create one. Hover over a branch to delete it.

You need to make a first commit before creating more branches.

## Push and Pull

**Fetch**, **Pull**, **Pull (Rebase)**, **Push** and **Force Push** are in the sync menu. With no remote yet, paste a repository address to publish to it.

## Signing in

When Git needs a password or token, Arc asks in its own window. It passes your answer to Git and doesn't keep it.

## Files Kept Out

Arc never stages `.folder.json` or `.arc/environments.json`, even with **Stage All**. They hold your auth and environment values.
