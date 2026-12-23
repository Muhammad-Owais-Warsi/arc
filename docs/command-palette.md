# Command Palette

The command palette lists everything you can do in Arc, with the shortcut for each. If you forget a shortcut, open the palette and search for the command instead.

Open it with `Ctrl+Shift+P` (`Cmd+Shift+P` on macOS), or from the Arc menu with **Command Palette**.

## Finding a Command

Type any part of a command's name. You don't need whole words: the letters only have to appear in order, so `tfp` finds **arc: toggle file panel**. Matches at the start of words rank first, and the matched letters are highlighted.

Press `Up` and `Down` to move, `Enter` to run the selected command, and `Escape` to clear the search or close the palette.

## Commands Depend on Where You Are

The palette shows the commands that work where your focus was when you opened it. With a request open you'll see commands such as **request: send request** and **request: save request**. With the file panel focused you'll see **file panel: rename item** and the other file commands.

## What You Can Do

Besides everything in Arc's menus and panels, the palette has commands you won't find anywhere else:

- **Git**: `git: push`, `git: pull`, `git: fetch`, `git: commit`, `git: stage all`, `git: stash all`, `git: branch` and more. They follow your repository: `git: init` appears in a folder that isn't one yet, and `git: push` only once there is a remote.
- **Fonts**: `arc: increase ui font size`, `arc: decrease buffer font size` and the matching reset commands. The code font also has `Ctrl+=`, `Ctrl+-` and `Ctrl+0`.
- **Appearance**: `theme: toggle mode` switches between the light and dark version of your theme.
- **Window**: `arc: minimize`, `arc: zoom` and `arc: toggle full screen`.
- **Files**: `file panel: reveal in file manager` and `file panel: open with system` for the selected file.
- **Help**: `arc: open docs`, `feedback: file bug report`, `feedback: request feature` and `arc: copy system specs into clipboard`.

## Recently Used Commands

Commands you've run from the palette appear at the top the next time you open it, most recent first. Arc keeps the last 20 on your computer, in `command_history.json` in Arc's data folder. See [Where Arc Keeps Files](https://muhammad-owais-warsi.github.io/arc/docs/files.md#agents-and-downloads).

## Command Names and Key Bindings

Each name in the palette maps to an action you can bind in `keymap.json`. Drop the space after the colon, write the words joined in title case, and use `::` instead of `:`. For example, **arc: toggle file panel** is `arc::ToggleFilePanel`. See [Key Bindings](https://muhammad-owais-warsi.github.io/arc/docs/key-bindings.md).
