# Environments

Environments let one request work against different servers or accounts. A new workspace starts with `local` and `production`.

## Variables

Write a variable as `{{name}}`. Arc fills it in from the **active** environment when it sends the request. Variables work in:

- the address
- query param and header values
- bodies, including form fields and file paths
- every auth field

A variable that isn't defined is sent as typed, such as `{{name}}`. The editors suggest variable names as you type.

## Switch Environments

Pick an environment from the menu at the top of the window, next to the workspace name. Type a new name there to create an environment.

## Edit Variables

Press `Ctrl+Alt+B` (`Cmd+Alt+B`) to open the Environments panel, then select an environment. Its editor is a table of keys and values. Switch a row off to keep it without using it. Press `Ctrl+S` (`Cmd+S`) to save.

Right-click an environment to copy its variables to another environment, or delete it.

## Keep Values Safe

- Environments are saved in `.arc/environments.json` in your workspace. Arc keeps that file out of Git.
- Agents only see a variable's name, such as `{{token}}`, never its value.
- Values are stored as plain text on your computer. Secret variables kept in your system's secure storage are [planned](https://github.com/Muhammad-Owais-Warsi/arc/issues/97).
