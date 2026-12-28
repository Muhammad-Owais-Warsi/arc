# Postman

Arc imports Postman collections, environments and globals.

## Export from Postman

- **A collection**: open its menu, select **Export** and choose **Collection v2.1**.
- **An environment**: open the environment's menu and export it.

## What Comes Over

| Postman | Arc |
|---|---|
| Collection, folder, request | Folder, folder, request |
| Method, address, headers | The same. A query in the address moves to Params. |
| Disabled rows | Kept, still switched off |
| Raw JSON, HTML and text bodies | The same body type |
| urlencoded and formdata | Form URL Encoded and Multipart Form, with file fields |
| GraphQL bodies | A GraphQL body with its query and variables |
| No Auth, Inherit, Bearer, Basic, API Key | The same, on collections, folders and requests |
| Follow redirects, max redirects, SSL checks | Request settings |
| `{{variables}}` | Kept as they are |
| Collection and folder variables | Variables on the same folders, for all environments |
| Environment files | A new environment, with its values in the workspace |
| Globals files | Workspace variables for all environments |

## Not Supported Yet

After an import, Arc lists everything it left out.

### Left Out

- Pre-request and test scripts. [Scripts are planned](https://github.com/Muhammad-Owais-Warsi/arc/issues/95).
- Saved example responses.
- Binary file bodies. The request comes over with an empty body.
- Descriptions and documentation.

### Imported Differently

- OAuth 1.0, OAuth 2.0, AWS Signature, Digest, Hawk, NTLM, Akamai EdgeGrid, JWT and ASAP auth become No Auth.
- XML, JavaScript and other raw body languages become Text.
- GraphQL bodies lose their schema hints.
- A form field with several files keeps only the first.
- Path variables such as `:id` stay in the address, without values.
- Dynamic variables such as `{{$guid}}` and `{{$timestamp}}` stay as text. Arc doesn't fill them in.
- Folders and requests are shown by name, not in Postman's order.
- The new environment isn't made active.

### Not Imported

- Other request settings, such as turning off cookies.
- Postman's cookie jar, proxy and certificate settings.
- Mock servers, monitors, flows, APIs and workspace settings.

## Files Arc Refuses

- **Collection v1**: export it again as Collection v2.1.
- **Old Postman data dumps**: export each collection on its own instead.
