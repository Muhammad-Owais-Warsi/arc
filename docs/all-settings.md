# All Settings

This is the complete reference for Arc's settings.

Open Settings with `Ctrl+,` (`Cmd+,`), or the settings file with `Ctrl+Alt+,` (`Cmd+Alt+,`). The settings file editor suggests keys as you type. An empty file is filled with the defaults.

## Auto Update

| Key | Default |
|---|---|
| `auto_update` | `true` |

See [Update](https://muhammad-owais-warsi.github.io/arc/docs/updates.md).

## Theme

| Key | Default | Options |
|---|---|---|
| `theme.name` | `"One Dark"` | Any built-in theme. See [Themes](https://muhammad-owais-warsi.github.io/arc/docs/themes.md). |
| `theme.mode` | `"system"` | `"light"`, `"dark"`, `"system"` |

## Fonts

| Key | Default |
|---|---|
| `font.family` | `"IBM Plex Sans"` |
| `font.size` | `18` |
| `font.buffer_family` | `"Lilex"` |
| `font.buffer_size` | `16` |

Sizes can be from 8 to 72.

## Panels

| Key | Default | Options |
|---|---|---|
| `panel.file_panel.sidebar_dock` | `"left"` | `"left"`, `"right"` |
| `panel.git_panel.sidebar_dock` | `"left"` | `"left"`, `"right"` |
| `panel.agent_panel.sidebar_dock` | `"right"` | `"left"`, `"right"` |

Each panel also has a `default_width`, which is `300` by default.

## Request Playground

| Key | Default | What it does |
|---|---|---|
| `playground.request_playground.response_dock` | `"bottom"` | Show responses at the `"bottom"` or `"right"` |
| `playground.request_playground.response_history` | `20` | Responses each saved request keeps, `0` to keep none |
| `playground.request_playground.stress_history` | `10` | Stress test runs each saved request keeps, `0` to keep none |
| `playground.request_playground.save_on_close` | `true` | Save a request when you close its tab |

## Agents

| Key | Default | What it does |
|---|---|---|
| `agent_servers` | `{}` | Your own agents. See [External Agents](https://muhammad-owais-warsi.github.io/arc/docs/external-agents.md). |
| `agent.favorite_models` | `[]` | Models pinned at the top of the model picker |
| `agent.read_variable_values` | `false` | Lets agents read variable values. Secret variables stay hidden. Agents can't change it. |
