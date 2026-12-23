# Key Bindings

Arc's key bindings can be changed. You can rebind any action, bind sequences of keys, and limit a binding to one part of the app.

## Keymap Editor

Open it with `Ctrl+K Ctrl+S`, or **Open Keymap** in the Arc menu. It lists every action, its keys, where it works and whether the binding is yours or a default.

- Type in the search box to filter by action name. Click the keyboard button to search by the keys you press instead, and **Aa** to match those keys exactly.
- The filter button shows only conflicts, only your bindings or only the defaults.
- Double-click a row, or press `Enter`, to change its keys. Press `Ctrl+K` to bind a new action. Right-click a row to edit, delete or copy it.
- While recording keys, every key you press is taken as part of the shortcut, `Enter` included, so click **Save** when you are done. Press `Escape` three times, or click the stop button, to stop recording.
- After you save, the list shows every binding for that action, with the one you just saved selected.

Changes go straight into your `keymap.json`. Changing or deleting a default adds your new keys and an `unbind` that turns the old keys off. The old default then stays in the list, dimmed, marked "This action is unbound". It can't be edited: change your own row instead. Deleting your last binding for an action removes that `unbind` too, so the default comes back.

A default that one of your bindings replaces on the same keys shows dimmed with an info icon, and two of your own bindings on the same keys are marked as a conflict. Saving a binding you already have is refused.

You can also ask the agent to change a shortcut, such as "open the theme picker with Ctrl+K Ctrl+E". It uses the same rules, and Arc asks you before anything is saved.

**Edit in JSON** (`Ctrl+E`) opens `keymap.json` itself, and **Open Default Key Bindings** in the Arc menu shows the built-in bindings, read only.

## Default Key Bindings

On macOS, use `Cmd` where this page says `Ctrl`, unless a row says otherwise.

### General

| Action | Keys |
|---|---|
| New request | `Ctrl+N` |
| Close tab | `Ctrl+W` |
| Reopen closed tab | `Ctrl+Shift+T` |
| Next or previous tab | `Ctrl+Tab`, `Ctrl+Shift+Tab` (also `Ctrl` on macOS) |
| Go to tab 1 to 9 | `Ctrl+1` to `Ctrl+9` |
| Go back or forward | `Alt+Left`, `Alt+Right` on Windows |
| Open settings | `Ctrl+,` |
| Open settings file | `Ctrl+Alt+,` |
| Keymap editor | `Ctrl+K Ctrl+S` |
| Command palette | `Ctrl+Shift+P` |
| Bigger code font | `Ctrl+=` |
| Smaller code font | `Ctrl+-` |
| Reset code font | `Ctrl+0` |
| Pick a theme | `Ctrl+K Ctrl+T` |
| Copy as code | `Ctrl+Shift+G` |
| Quit | `Ctrl+Q` |

### Panels

| Action | Keys |
|---|---|
| File panel | `Ctrl+B` |
| Environment panel | `Ctrl+Alt+B` |
| Git panel | `Ctrl+Alt+G` |
| Response | `Ctrl+J` |
| Agent panel | `Ctrl+Shift+/` |
| Threads | `Ctrl+Alt+J` |

### Requests

| Action | Keys |
|---|---|
| Send | `Ctrl+Enter` |
| Stress test | `Ctrl+Shift+Enter` |
| Cancel | `Ctrl+.` |
| Save | `Ctrl+S` |
| Go to the URL bar | `Ctrl+L` |

### File Panel

| Action | Keys |
|---|---|
| New file | `Ctrl+N` |
| New folder | `Alt+N` on Windows, `Ctrl+Alt+N` on Linux, `Cmd+Alt+N` on macOS |
| Rename | `Enter` or `F2` |
| Move to Recycle Bin or Trash | `Delete` or `Backspace` |
| Delete for good | `Shift+Delete` on Windows and Linux, `Cmd+Delete` on macOS |
| Copy as cURL | `Ctrl+Shift+C` |
| Copy path | `Shift+Alt+C` on Windows, `Ctrl+Alt+C` on Linux, `Cmd+Alt+C` on macOS |
| Stress test | `Ctrl+Shift+Enter` |

### Agents

| Action | Keys |
|---|---|
| Allow once | `Alt+Shift+A` |
| Allow always | `Alt+Shift+Q` |
| Reject | `Alt+Shift+X` |
| New thread (in the Agent Panel) | `Ctrl+N` |
| Thread history (in the threads list) | `Ctrl+G` |
| Delete thread | `Shift+Backspace` |

## User Keymaps

Your own key bindings go in `keymap.json`, in the folder listed in [Where Arc Keeps Files](https://muhammad-owais-warsi.github.io/arc/docs/files.md). They're loaded over the defaults, so anything there wins.

### Keybinding Syntax

The file is a list of sections. Each has `bindings`, and can have a `context` and an `unbind`:

```
[
  { "bindings": { "ctrl-shift-enter": "request::SendRequest" } },
  { "context": "RequestPlayground", "bindings": { "ctrl-s": "request::SaveRequest" } },
  { "bindings": { "ctrl-w": null } }
]
```

- Modifiers are joined with `-`, such as `ctrl-shift-tab`.
- Separate the keys of a sequence with a space, such as `"ctrl-k ctrl-s"`.
- `null` turns a key off.
- On macOS, use `cmd-` instead of `ctrl-`.

### Contexts

A binding with a `context` only works in that part of the app. The deepest match wins. Contexts include `Workspace`, `RequestPlayground`, `ResponsePanel`, `FilePanel`, `EnvPanel`, `EnvPlayground`, `GitPanel`, `AgentPanel`, `ThreadsSidebar`, `StressTest` and `KeymapEditor`. Join them with `>` for one inside another, such as `AgentPanel > Input`.

A section with a mistake is skipped, and the rest still work.

### Actions

Every command in the [command palette](https://muhammad-owais-warsi.github.io/arc/docs/command-palette.md) is an action you can bind. The palette name **arc: toggle file panel** is the action `arc::ToggleFilePanel`.
