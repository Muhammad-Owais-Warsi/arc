# Importing from Postman

Arc imports Postman collections and environments exported as JSON.

There are three ways to do it:

- **Arc menu → Import From → Postman**, then pick one or more files.
- Drag the files onto the file panel.
- Ask the agent, for example: *import C:\Users\me\Downloads\Shop API.postman_collection.json*.

In Postman, export a collection with **Export → Collection v2.1**, and an environment with **Export** from the environment's menu.

## What comes over

| Postman | Arc |
| --- | --- |
| Collection | A folder in the workspace, named after the collection |
| Folder | A folder |
| Request | A request file |
| Method, address, headers | The same; any query in the address moves to the Params table |
| Disabled headers, params and form fields | Kept, still disabled |
| Raw JSON, HTML and text bodies | The same body type |
| Form URL encoded and form data bodies | Form and Multipart bodies, with file fields kept as file paths |
| GraphQL body | A JSON body holding `query` and `variables` |
| No Auth, Inherit, Bearer, Basic, API Key | The same, on the collection, folders and requests |
| Follow redirects, max redirects, SSL certificate check | Request settings |
| `{{variables}}` | Left as they are |
| Collection variables | A new environment named after the collection |
| Environment file | A new environment |

Nothing in the workspace is overwritten. If a name is taken, the import becomes "Shop API (2)". Names that Windows doesn't allow in file names are changed, for example `a/b` becomes `a-b`.

## Not supported yet

After an import, Arc lists everything it left out. The agent gets the full list, with each request's path.

**Left out**

- Pre-request scripts and test scripts, on the collection, folders and requests.
- Saved example responses.
- Binary file bodies. The request is imported with an empty body.
- Descriptions and documentation.

**Imported differently**

- OAuth 1.0, OAuth 2.0, AWS Signature, Digest, Hawk, NTLM, Akamai EdgeGrid, JWT and ASAP auth. The request is imported with No Auth.
- XML, JavaScript and other raw body languages. They are imported as Text.
- GraphQL. It becomes a plain JSON body, without schema hints.
- A form data field with several files. Only the first file is kept.
- Path variables such as `:id` in `/users/:id`. They stay in the address as `:id`, and their values are not filled in.
- Dynamic variables such as `{{$guid}}` and `{{$timestamp}}`. They are kept as text, and Arc doesn't fill them in.
- The order of folders and requests. Arc shows them by name.
- The new environment isn't made active. Pick it in the environment menu before sending.

**Not imported at all**

- Other request settings, such as turning off cookies or body pruning.
- Postman's cookie jar, proxy and client certificate settings.
- Mock servers, monitors, flows, APIs and workspace settings.

**Files Arc refuses**

- Collections in Postman's old v1 format. Export them again as Collection v2.1.
- Full Postman data dumps. Export each collection on its own instead.
