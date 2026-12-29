# Requests

A request is a method, an address and everything sent with it. Each saved request is a file in your workspace.

## Create a Request

- Press `Ctrl+N` (`Cmd+N`) for a new, unsaved request tab.
- Or right-click a folder in the file panel and select **Create File**.

Press `Ctrl+S` (`Cmd+S`) to save. A dot on the tab means it has unsaved changes.

## Method and Address

Pick a method from the list next to the URL bar: GET, POST, PUT, PATCH, DELETE, HEAD or OPTIONS. Type the address in the URL bar, or press `Ctrl+L` (`Cmd+L`) to jump there.

Variables such as `{{baseUrl}}` show as pills when they're defined in the active environment. See [Environments](https://muhammad-owais-warsi.github.io/arc/docs/environments.md).

## Query Params and Headers

The **Params** and **Headers** tabs are tables of keys and values. Switch a row off to keep it without sending it.

A query string typed in the address moves into the Params table.

You can paste many rows at once. Arc understands:

- a JSON object, such as `{"page": "1", "limit": "20"}`
- a query string, such as `page=1&limit=20`
- one `key: value` pair per line

A header you add yourself wins over the one set by [Authorization](https://muhammad-owais-warsi.github.io/arc/docs/auth.md).

## Send

Press `Ctrl+Enter` (`Cmd+Enter`), or select **Send**. Press `Ctrl+.` (`Cmd+.`) to cancel a request that's still going.

The arrow next to **Send** also offers **Stress Test**. See [Stress tests](https://muhammad-owais-warsi.github.io/arc/docs/stress-tests.md).

## Response History

A saved request keeps its last 20 responses, and shows the latest again when you reopen it.

- Select the clock in the response header to see past responses, with their time, status, duration, size and environment.
- Pick one to see it. **Compare with Latest** shows what changed in the status, headers and body, and **Back to Latest** returns.
- **Clear History** in the same menu removes a request's past responses.

Responses are encrypted and stored on your computer, outside the workspace, so they never go into Git. History follows a request when you move or rename it. Bodies over 5 MB are cut short.

Change how many are kept, or turn it off, with **Responses to Keep** in Settings, under **Request Playground**.

## Request Settings

The **Settings** tab controls how one request is sent:

| Setting | Default |
|---|---|
| Timeout | None |
| HTTP version | Auto (also HTTP/1.1 or HTTP/2) |
| Verify SSL certificates | On |
| Follow redirects | On, up to 10 |
| Send Referer on redirect | On |
| Send cookies | On |
| Save cookies | On |
