# Bruno

Arc imports Bruno collections with their folders, requests and environments.

## What to Pick

- **A collection folder**: pick its `bruno.json` file, or its `opencollection.yml` file for collections saved as YAML. Or drop the whole folder onto the file panel.
- **An export**: in Bruno, open the collection's menu, select **Share** or **Export**, and pick the file it saves. Bruno's JSON export and YAML export both work.
- **An environment export**: Arc adds it as a new environment.

Picking any request file inside a collection also works. Arc finds the collection it belongs to.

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
| Follow redirects and max redirects | Request settings |
| `{{variables}}` | Kept as they are |
| Collection variables | A new environment named after the collection |
| Environments | A new environment for each one |

## Not Supported Yet

After an import, Arc lists everything it left out.

### Left Out

- Pre-request, post-response and test scripts. [Scripts are planned](https://github.com/Muhammad-Owais-Warsi/arc/issues/95).
- Assertions.
- Variables set on a folder or a request. Collection variables and environments do come over.
- Secret values. The variable comes over with an empty value, so you can fill it in.
- Saved examples.
- gRPC and WebSocket requests.
- Binary file bodies. The request comes over with an empty body.
- Docs and descriptions.

### Imported Differently

- OAuth 1.0, OAuth 2.0, AWS Signature, Digest, NTLM, WSSE and Akamai EdgeGrid auth become No Auth.
- XML and SPARQL bodies become Text.
- A form field with several files keeps only the first.
- Folders and requests are shown by name, not in Bruno's order.
- The new environments aren't made active.

### Not Imported

- Other request settings, such as timeouts and URL encoding.
- Bruno's proxy, certificate and client settings.
- `.env` files and process variables.
