# Authorization

Set how a request signs in from its **Authorization** tab.

## Types

| Type | What Arc sends |
|---|---|
| Inherit from Folder | Whatever the nearest folder above sets. This is the default. |
| No Auth | Nothing |
| Bearer | `Authorization: Bearer <token>` |
| Basic Auth | `Authorization: Basic` with your username and password |
| API Key | Your key and value, as a header or a query param |

Every field can use variables, such as `{{token}}`.

## Folder Auth

Set auth once for a whole folder, or the whole workspace:

1. Right-click the folder, or the workspace at the top, in the file panel.
2. Select **Folder Settings…**.
3. Pick the auth.

Requests set to **Inherit from Folder** use the nearest folder's auth. If no folder sets any, they send none.

Folder auth is saved in a `.folder.json` file in that folder. Arc keeps this file out of Git, so your tokens aren't committed.

## Not Supported Yet

OAuth 1.0, OAuth 2.0, Digest, AWS Signature, NTLM and other sign-in types. A Bearer token from your provider works in the meantime.
