# Keymaps

One default file per OS — `default-macos.json` uses `cmd-` chords,
`default-windows.json` / `default-linux.json` use `ctrl-`. This split is
mandatory, not stylistic: gpui matches modifiers exactly, and on Windows
Ctrl reports `control` (the Win key is `platform`), so a `cmd-` chord can
never fire there. Same rule applies to your own `keymap.json`.

## Schema

A top-level array of sections:

```jsonc
[
  {
    "context": "RequestPlayground",   // optional; empty/absent = global
    "use_key_equivalents": true,       // optional; macOS non-QWERTY layouts
    "unbind": {                        // optional; processed before bindings
      "cmd-n": ["gpui::Unbind", "tabs::NewRequestTab"]
    },
    "bindings": {
      "cmd-s": "request::SaveRequest",          // plain action
      "cmd-1": ["tabs::ActivateTab", 0],        // action with argument
      "cmd-w": null                             // disabled chord
    }
  }
]
```

- Chords are whitespace-separated strokes, modifiers joined with `-`
  (`"cmd-k cmd-s"`, `"ctrl-shift-tab"`).
- Contexts form a stack from the focused element up; deeper wins
  (`RequestPlayground` beats global). Available: `RequestPlayground`,
  `FilePanel`, `EnvPanel`, `EnvPlayground`, `ResponsePanel`.
- Later files win over earlier ones: defaults, then your `keymap.json`.
- A broken section never breaks the rest — it is skipped with an error
  on stderr.

## Finding action names

Open the command palette (`cmd-shift-p`). Every name it lists is an action:
`arc: toggle file panel` is `arc::ToggleFilePanel`.

## Default chords

| Chord | Action |
|---|---|
| `cmd-n` | New request tab (`tabs::NewRequestTab`) |
| `cmd-w` | Close active tab (`tabs::CloseTab`) |
| `cmd-shift-t` | Reopen closed request (`tabs::ReopenClosedTab`) |
| `ctrl-tab` / `ctrl-shift-tab` | Next / previous tab |
| `cmd-1`…`cmd-9` | Activate tab by strip position |
| `cmd-,` | Open settings (`arc::OpenSettings`) |
| `cmd-alt-,` | Open the settings file in your editor (`arc::OpenSettingsFile`) |
| `cmd-q` | Quit (`arc::QuitArc`) |
| `cmd-b` / `cmd-alt-b` / `cmd-j` | Toggle file panel / env panel / response |
| `cmd-shift-p` | Command palette (`command_palette::Toggle`) |
| `cmd-=` / `cmd--` / `cmd-0` | Code font size (`arc::IncreaseBufferFontSize`, `arc::DecreaseBufferFontSize`, `arc::ResetBufferFontSize`) |
| `cmd-k cmd-t` | Select theme (`arc::ThemeChange`) |
| `cmd-k cmd-s` | Keymap editor (`arc::OpenKeymap`) |
| `cmd-e` (keymap editor) | Open `keymap.json` (`arc::OpenKeymapFile`) |
| `cmd-k` (keymap editor) | Create a binding (`keymap_editor::CreateBinding`) |
| `cmd-s` | Save request |
| `cmd-enter` | Send / stop request |
| `cmd-.` | Cancel request |
| `cmd-l` | Focus URL bar |
| `cmd-alt-n` (files) | New folder |
| `enter` / `f2` (files) | Rename · `backspace`/`delete` delete · `cmd-backspace` trash |
| `cmd-alt-c` (files) | Copy path |

Your overrides live in `~/.config/.arc/keymap.json` (seeded from
`initial-keymap.json` on first launch).
