# Secrets

Arc keeps everything on your computer, with no account and no cloud. This page covers where your tokens and passwords live, and who can see them.

## Where Values Live

| What | Where |
|---|---|
| Environment variables | `.arc/environments.json` in your workspace |
| Folder auth | `.folder.json` in that folder |
| Request auth and headers | The request's own file |

These are plain text files on your computer.

## Git

Arc never stages `.arc/environments.json` or `.folder.json`, even with **Stage All**, and **Initialize Repository** adds them to `.gitignore`.

> **Warning**: A token typed straight into a request's Authorization tab or a header is saved in the request's file, and request files are committed. Use a variable such as `{{token}}` instead.

If you create the repository yourself with `git init`, add both files to `.gitignore`.

## Agents

- Agents see variable names such as `{{token}}`, never their values.
- Passwords, tokens, API keys and cookie values are shown to agents as `<hidden by Arc>`.
- If those values appear in a response, a diff or generated code, Arc hides them there too.

See [Tool Permissions](https://muhammad-owais-warsi.github.io/arc/docs/tool-permissions.md).

## Updates

Updates are signed and checked before Arc installs them. See [Update](https://muhammad-owais-warsi.github.io/arc/docs/updates.md).

## Planned

Secret variables whose values live in your system's secure storage, so they never touch the workspace, are [planned](https://github.com/Muhammad-Owais-Warsi/arc/issues/97).
