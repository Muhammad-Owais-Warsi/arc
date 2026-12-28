# Bruno

Arc imports Bruno collections with their folders, requests and environments. Both of Bruno's formats work, the classic `.bru` files and the newer YAML files.

## What to Pick

Open the Arc menu, select **Import From** and then **Bruno**, or drop a file or folder onto the file panel.

- **A collection folder**: pick its `bruno.json` file, or its `opencollection.yml` file for collections saved as YAML. Or drop the whole folder.
- **An export**: in Bruno, open the collection's menu, select **Share** or **Export**, and pick the file it saves. Bruno's JSON export and YAML export both work.
- **An environment export**: Arc adds it as a new environment.

Picking any request file inside a collection also works. Arc finds the collection it belongs to and imports all of it.

Arc copies the requests into your workspace. Your Bruno collection isn't changed, and later changes to it don't carry over.

## What Comes Over

| Bruno | Arc |
|---|---|
| Collection, folder, request | Folder, folder, request |
| Method, address, query params, headers | The same. A query in the address moves to Params. |
| Path params such as `:id` | Filled into the address with their values |
| Disabled rows | Kept, still switched off |
| JSON and text bodies | The same body type |
| Form URL Encoded and Multipart Form | The same, with file fields |
| GraphQL requests | A GraphQL body with its query and variables |
| No Auth, Inherit, Bearer, Basic, API Key | The same, on collections, folders and requests |
| Collection and folder headers | Added to each request inside them |
| Follow redirects, max redirects, timeout | Request settings |
| `{{variables}}` | Kept as they are |
| Collection and folder variables | Variables on the same folders, for all environments |
| Request variables | Moved to the request's folder. A request keeps its own only when the folder already uses that name. |
| Environments | A new environment for each one, with its values on the collection's folder |

### Headers Bruno Adds for You

Bruno sends a `Content-Type` header for JSON, text, XML and SPARQL bodies when the request doesn't set one. Arc only sends the headers listed on the request, so the import adds that header to the request. It's `application/json`, `text/plain`, `application/xml` or `application/sparql-query`, the same as Bruno sends. A `Content-Type` set on the request, its folder or the collection is kept instead.

### Files in Form Fields

Bruno saves file paths relative to the collection folder. When you import a collection folder, Arc points those paths at the files in that folder, so keep the collection where it is or the uploads won't find their files. Exports don't say where the collection was, so their file paths come over as they were saved. Check them before sending.

## Not Supported Yet

After an import, Arc lists what it left out and how many of each. The lists below say what each line means.

### Left Out

- **Scripts**: pre-request, post-response and test scripts, on requests, folders and the collection. [Scripts are planned](https://github.com/Muhammad-Owais-Warsi/arc/issues/95).
- **Assertions**: the checks in a request's Assert tab.
- **Variables set from a response**: the post-response variables in a request's Vars tab. Variables set before the request do come over.
- **Secret values**: the variable comes over marked as secret, with an empty value, so you can fill it in. Bruno keeps secrets out of its files, so they were never in the collection.
- **Saved examples**: example responses saved on a request.
- **gRPC and WebSocket requests**: Arc doesn't have these request types yet. HTTP and GraphQL requests in the same collection still come over.
- **Binary file bodies**: a body made of one file. The request comes over with an empty body.
- **Files Arc couldn't read**: a request file that isn't valid `.bru` or YAML. The rest of the collection still comes over.

### Imported Differently

- **Auth Arc doesn't have yet**: OAuth 1.0, OAuth 2.0, AWS Signature, Digest, NTLM, WSSE and Akamai EdgeGrid become No Auth. Requests that inherit one of these from a folder or the collection get No Auth too.
- **XML and SPARQL bodies** become Text bodies, with the `Content-Type` Bruno would send.
- **Collection and folder headers** are copied into each request. To change one later, change it on each request.
- **Path params without a value** stay in the address as `:name`.
- **A form field with several files** keeps only the first.
- **Dynamic variables** such as `{{$randomInt}}` and `{{$guid}}`, and process variables such as `{{process.env.API_KEY}}`, stay as text. Arc doesn't fill them in.
- **Order**: folders and requests are shown by name, not in Bruno's order.
- **Environments** aren't made active. Pick one from the menu at the top of the window, next to the workspace name. If an environment with the same name already exists, the new one gets a number, such as `Local (2)`.

### Not Imported

These aren't listed after an import.

- **Docs**: the notes in a request's, folder's or collection's Docs tab.
- **Other request settings**, such as URL encoding.
- **Collection settings** in `bruno.json`, such as proxy, client certificates, presets and the list of ignored folders.
- **`.env` files**: Arc never reads them, so secrets in them stay on your machine.
- **Folders Arc skips**: folders whose names start with a dot, such as `.git`, and `node_modules`.

## Files Arc Refuses

- **A folder that isn't a Bruno collection**: Arc looks for a `bruno.json` or `opencollection.yml` file in the folder you drop.
- **A request file outside a collection**: pick the collection's `bruno.json` or `opencollection.yml` instead.
