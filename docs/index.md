# Getting Started

Arc is an open source API client with built-in support for coding agents.

This guide covers the essential commands, workspace setup and navigation basics.

## Quick Start

### Welcome Page

When you open Arc for the first time, a short setup page lets you pick a theme, install an agent, import collections and choose whether Arc updates itself. Select **Finish Setup** or press `Ctrl+Enter` (`Cmd+Enter` on macOS).

After that, the Welcome page offers quick actions to create a request, create or open a workspace, or browse your agent threads. To reopen it, open the Help menu and select **Show Welcome**.

### 1. Open a Workspace

A workspace is a folder of requests, folders and environments. Select **Create Workspace** on the Welcome page and give it a name. Arc creates two environments in it, `local` and `production`.

To switch workspaces later, select the workspace name at the top left of the window.

### 2. Learn the Essential Commands

Press `Ctrl+Shift+P` (`Cmd+Shift+P`) to open the [command palette](https://muhammad-owais-warsi.github.io/arc/docs/command-palette.md). It lists everything you can do where you are, with each shortcut, so it's the quickest way to find a command you can't remember.

| Action | Windows & Linux | macOS |
|---|---|---|
| New request | `Ctrl+N` | `Cmd+N` |
| Send | `Ctrl+Enter` | `Cmd+Enter` |
| Save | `Ctrl+S` | `Cmd+S` |
| Close tab | `Ctrl+W` | `Cmd+W` |
| Copy as code | `Ctrl+Shift+G` | `Cmd+Shift+G` |
| Command palette | `Ctrl+Shift+P` | `Cmd+Shift+P` |
| Pick a theme | `Ctrl+K` | `Cmd+K` |
| Open settings | `Ctrl+,` | `Cmd+,` |

See [Key Bindings](https://muhammad-owais-warsi.github.io/arc/docs/key-bindings.md) for the full list.

### Panel Layout

| Panel | Windows & Linux | macOS | Shows |
|---|---|---|---|
| Files | `Ctrl+B` | `Cmd+B` | Requests and folders |
| Environments | `Ctrl+Alt+B` | `Cmd+Alt+B` | Environments and variables |
| Git | `Ctrl+Alt+G` | `Cmd+Alt+G` | Changes, history and branches |
| Response | `Ctrl+J` | `Cmd+J` | The latest response |
| Agent | `Ctrl+Shift+/` | `Cmd+Shift+/` | Your agent chat |

Each panel can sit on the left or the right. Change it in Settings, under **Panels**.

### 3. Configure Arc

Open Settings with `Ctrl+,` (`Cmd+,`), or edit the settings file directly with `Ctrl+Alt+,` (`Cmd+Alt+,`). See [All Settings](https://muhammad-owais-warsi.github.io/arc/docs/all-settings.md).

### 4. Send Your First Request

1. Press `Ctrl+N` (`Cmd+N`).
2. Type an address in the URL bar, such as `https://httpbin.org/get`.
3. Press `Ctrl+Enter` (`Cmd+Enter`).

The response opens below the request.

> **Tip**: Paste a cURL command into the URL bar and Arc fills in the whole request.

### 5. Try an Agent

Open the Agent Panel with `Ctrl+Shift+/` (`Cmd+Shift+/`), install an agent and ask it to build or send a request. Arc asks before it sends anything that can change data. See [AI](https://muhammad-owais-warsi.github.io/arc/docs/ai.md).

## Coming from Another API Client?

Arc imports Postman collections and environments, and OpenAPI files. See [Importing](https://muhammad-owais-warsi.github.io/arc/docs/import.md).

## Join the Community

Arc is open source. Join us on [GitHub](https://github.com/Muhammad-Owais-Warsi/arc) to report bugs, suggest features or contribute code. See what's coming on the [roadmap](https://muhammad-owais-warsi.github.io/arc/#roadmap).
