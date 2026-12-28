# Variables & Environments

Variables let one request work against different servers or accounts. Write a variable as `{{name}}`, and Arc fills it in when it sends the request. Variables work in:

- the address
- query param and header values
- bodies, including form fields and file paths
- every auth field

A variable that isn't set is shown in red and sent as typed, such as `{{name}}`. The editors suggest variable names as you type.

## Where Variables Live

| Place | Where to edit it | Who can use it |
|---|---|---|
| Workspace | **Workspace Variables**, in the environment menu | Every request |
| Folder | The folder's **Variables** tab | Requests in that folder and the folders inside it |

A collection is a folder too, so an imported collection keeps its variables on its folder.

When a name is set in more than one place, the closest one wins: the request's folder, then each folder above it, then the workspace. A folder row that wins over a value above it says so, such as **Overrides Workspace**.

Requests saved by older versions of Arc can have their own variables. They still work, and win over folders and the workspace. Such a request shows a **Variables** tab while it has any.

## Environments

An environment is a name, such as `local` or `production`, that picks which values Arc uses. A new workspace starts with `local` and `production`.

Each variable has an **Environment** field. Leave it on **All** to use the value everywhere, or pick one or more environments. In one place, a value for the active environment wins over an **All** value.

Pick the active environment from the menu at the top of the window, next to the workspace name. **No environment** uses only the **All** values.

## Manage Environments

Everything happens in the environment menu.

- **Create**: type a new name and press `Enter`.
- **Rename**: point at an environment and select the pencil, or highlight it and press `F2`.
- **Copy**: select the copy button. The copy gets that environment's values in every folder and the workspace, and Arc asks you to name it.
- **Delete**: select the bin, or highlight it and press `Delete`. Arc says how many values that removes and asks first. It can't be undone.

## Make and Change Variables

- **From selected text**: select text in a field, right-click and select **Make Variable…**. Name it, pick a folder or the workspace, and pick an environment. Arc puts `{{name}}` in place of the text.
- **On hover**: point at a `{{name}}` to see its value and where it's set. Change the value right there and press `Enter`. A value used in all environments has **Only for production** (or your active environment) to keep the change to one environment. **Open** takes you to the page where it's set.
- **When it isn't set**: the hover card has a value field and **Add to** buttons for each folder above the request and the workspace.
- **Find Variable**: open the command palette and run **Find Variable**. It lists every place a name is set, with its environment, and opens the one you pick.

## Keep Values Safe

- Workspace variables are saved in `.arc/environments.json`, and a folder's in its `.folder.json`. Arc keeps both out of Git.
- To keep a value out of the workspace, select the lock in its value field. Arc encrypts the value and stores it on your computer, outside the workspace.
- New variables with names like `token`, `password` or `api_key` start out secret. Select the lock again to make one plain.
- Agents see each variable's name, where it's set and its environment, but not its value. To let them read values, turn on **Let Agents Read Variable Values** in Settings, under **Agents**. Agents can suggest it but can't turn it on. Secret variables stay hidden either way.
- Other values are plain text in those files. See [Secrets](https://muhammad-owais-warsi.github.io/arc/docs/secrets.md).
