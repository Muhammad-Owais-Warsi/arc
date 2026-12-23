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
| `.folder.json` | A folder's auth |
| `.arc/environments.json` | Your environments and their values |

Both are kept out of Git, so tokens and passwords stay on your computer.
