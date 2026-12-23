# Bodies

Pick a body type in the request's **Body** tab.

## Raw

Plain text in one of three formats:

- **JSON** (the default). Arc formats it when you save, and tells you if it isn't valid JSON.
- **Text**
- **HTML**

## Form URL Encoded

A table of keys and values, sent as `application/x-www-form-urlencoded`.

## Multipart Form

A table where each field is text or a file. Pick a file from your computer. Arc reads it when you send the request, so the request always sends the file's latest version.

## GraphQL

Write the query in the top editor and its variables as JSON below. Arc sends them as `{"query": …, "variables": …}` and sets `Content-Type: application/json` unless you set your own.

## Variables in Bodies

`{{variables}}` are filled in everywhere in a body: in raw text, in GraphQL, and in form keys, values and file paths. The editors suggest variable names as you type.

## Not Supported Yet

- A body made of one binary file.
