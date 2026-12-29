# Secrets

Arc keeps everything on your computer, with no account and no cloud. This page covers where your tokens and passwords live, and who can see them.

## Where Values Live

| What | Where |
|---|---|
| Workspace variables | `.arc/environments.json` in your workspace |
| Folder auth and variables | `.folder.json` in that folder |
| Secret variables | Arc's own folder on your computer, encrypted |
| Response history | Arc's own folder on your computer, encrypted |
| Stress test history | Arc's own folder on your computer, encrypted |
| Request auth and headers | The request's own file |

Everything except secret variables is plain text.

## Secret Variables

Select the lock in a variable's value field to make it secret, and again to make it plain. New variables with names like `token`, `password` or `api_key` start out secret.

Secret values are encrypted, and the key is kept by your system:

| System | Where the key is kept |
|---|---|
| Windows | Protected by your Windows account |
| macOS | Your Keychain |
| Linux | A file only you can read |

The workspace files keep the name, never the value, so a teammate who opens the workspace fills in their own.

## Git

Arc never stages `.arc/environments.json` or `.folder.json`, even with **Stage All**, and **Initialize Repository** adds them to `.gitignore`.

> **Warning**: A token typed straight into a request's Authorization tab or a header is saved in the request's file, and request files are committed. Use a variable such as `{{token}}` instead.

If you create the repository yourself with `git init`, add both files to `.gitignore`.

## Agents

- Agents see variable names such as `{{token}}`, not their values, unless you turn on **Let Agents Read Variable Values** in Settings. Secret variables stay hidden either way.
- Passwords, tokens, API keys and cookie values are shown to agents as `<hidden by Arc>`.
- If those values appear in a response, a diff or generated code, Arc hides them there too.

See [Tool Permissions](https://muhammad-owais-warsi.github.io/arc/docs/tool-permissions.md).

## Updates

Updates are signed and checked before Arc installs them. See [Update](https://muhammad-owais-warsi.github.io/arc/docs/updates.md).
