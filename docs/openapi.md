# OpenAPI

Arc imports OpenAPI 3 and Swagger 2.0 files, in JSON or YAML.

## What You Get

- **A folder** named after the API's title.
- **A folder for each tag.** Operations without a tag go at the top.
- **A request for each operation**, named after its summary, its operation ID or its method and path.
- **A new environment** with a `baseUrl` variable, taken from the first server, plus empty variables for any sign-in, such as `bearerToken`.

Every request address starts with `{{baseUrl}}`.

## Parameters

| OpenAPI | Arc |
|---|---|
| Path parameters | Filled into the address with their example, or a `{{variable}}` |
| Query parameters | Params |
| Header parameters | Headers |
| Required parameters | Switched on |
| Optional parameters | Kept, switched off |

Values come from the parameter's example, then its default, then the first allowed value.

## Bodies

- **JSON** bodies use the example in the file, or a sample built from the schema.
- **Form** and **multipart** bodies get a field for each property. Binary fields become file fields.
- **Text** and **XML** bodies become Text.

## Authorization

| Security scheme | Arc |
|---|---|
| HTTP Bearer | Bearer, `{{bearerToken}}` |
| HTTP Basic | Basic, `{{username}}` and `{{password}}` |
| API key in a header or query | API Key, `{{apiKey}}` |
| OAuth 2.0 and OpenID Connect | Bearer, `{{accessToken}}` |

The API's default security becomes the folder's auth. Operations with their own security get that instead.

## Not Supported Yet

### Listed After the Import

- Binary file bodies. The request comes over with an empty body.
- API keys in a cookie, Digest and other HTTP schemes, and mutual TLS. These requests come over with No Auth.

### Also Not Imported

- Servers after the first one.
- Cookie parameters.
- `Accept`, `Content-Type` and `Authorization` header parameters.
- Responses and their examples, descriptions, webhooks and callbacks.
- References to other files. References inside the same file work.
- OAuth 2.0 flows. You get a token variable to fill in yourself.
- Tags after the first one on an operation.
- When a security requirement offers alternatives, Arc uses the first.

## Files Arc Refuses

- Swagger versions older than 2.0.
- Files with no paths.
- YAML files that aren't OpenAPI or Swagger.
