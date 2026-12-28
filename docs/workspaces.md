# Workspaces and Files

A workspace is a folder of requests. Everything in it is plain JSON files on your computer, with no account and no cloud.

## Open and Switch Workspaces

Select the workspace name at the top left. The list shows your workspaces. Type a new name to create one.

If you save a request with no workspace open, Arc creates one called **My Workspace**.

## The File Panel

Press `Ctrl+B` (`Cmd+B`) to show or hide it. It shows your folders and requests, with each request's method.

Right-click a request or folder to:

- create a file or folder
- rename it (`Enter` or `F2`)
- copy its path
- move it to the Recycle Bin or Trash (`Delete`)
- delete it for good (`Shift+Delete`), after you confirm

Drag requests and folders to move them. Open tabs follow along.

Drop Postman or OpenAPI files onto the panel to import them. See [Importing](https://muhammad-owais-warsi.github.io/arc/docs/import.md).

## Files on Disk

A request is a `.json` file named after it:

```
{
  "version": 1,
  "name": "Create user",
  "url": "{{baseUrl}}/users",
  "method": "POST",
  "headers": [{ "key": "Content-Type", "value": "application/json", "active": true }],
  "auth": { "type": "inherit" },
  "body": { "body_type": "JSON", "body": "{\"name\": \"Ada\"}" }
}
```

Other files Arc keeps in a workspace:

| File | What it holds |
|---|---|
| `.folder.json` | A folder's auth and variables |
| `.arc/environments.json` | Your environments and workspace variables |

Both are kept out of Git, so tokens and passwords stay on your computer.

## File Versions

Request files and `environments.json` start with a `version`, the file format they use. Arc adds it whenever it saves, and treats a file without one as version 1.

When a later Arc changes the format, it updates older files as it opens them. An older Arc that opens a file from a newer format can still read it, but won't save over it, so nothing the newer version added gets lost. It tells you to update instead. This matters when teammates share a workspace through Git and aren't all on the same Arc version.
