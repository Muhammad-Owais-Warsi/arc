# Where Arc Keeps Files

Everything Arc stores is on your computer.

## Settings and Workspaces

| System | Folder |
|---|---|
| Windows | `%APPDATA%\.arc-api-client` |
| macOS | `~/Library/Application Support/.arc-api-client` |
| Linux | `~/.config/.arc-api-client` |

This folder holds:

- `settings.json` and `keymap.json`
- one folder for each workspace, with its requests and environments
- your cookies
- the list of agent threads

## Agents and Downloads

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\arc-api-client` |
| macOS | `~/Library/Application Support/arc-api-client` |
| Linux | `~/.local/share/arc-api-client` |

This folder holds installed agents, downloaded updates and the command palette's recently used commands (`command_history.json`). Remove a single agent with **Remove** in the agent list.

## Remove Everything

Uninstalling Arc keeps both folders. Delete them to remove your requests, settings and agents too. Back up any workspace you want to keep first.
