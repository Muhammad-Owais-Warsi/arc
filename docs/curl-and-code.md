# cURL & Code

## Paste a cURL Command

Paste a command that starts with `curl` into the URL bar. Arc turns it into a request: method, address, query params, headers, body, auth and cookies.

Arc understands these options:

| Option | Becomes |
|---|---|
| `-X`, `--request`, `--url` | Method and address |
| `-H`, `--header` | Headers |
| `-d`, `--data`, `--data-raw`, `--data-binary`, `--json` | Body |
| `--data-urlencode`, `-G` | Query params |
| `-u`, `--user` | Basic auth |
| `--oauth2-bearer`, an `Authorization: Bearer` header | Bearer auth |
| `-b`, `--cookie` | Cookie header |
| `-k`, `-m`, `--max-redirs`, `--http1.1`, `--http2` | Request settings |

Multipart forms (`-F`, `--form`) aren't read yet.

## Copy as Code

Press `Ctrl+Shift+G` (`Cmd+Shift+G`) to see the open request as code in:

- cURL
- JavaScript Fetch
- Axios
- Python (`requests`)
- Rust (`reqwest`)

To copy a saved request as cURL straight away, right-click it in the file panel and select **Copy as cURL**.
