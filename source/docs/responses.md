# Responses

The response opens below the request, or on the right if you set **Response** to the right in Settings. Press `Ctrl+J` (`Cmd+J`) to show or hide it.

## What You See

The status line shows the status code with a coloured dot, the time taken and the size. Select the size for a breakdown of what was sent and received.

When a request fails before a response arrives, the status line says why, such as **Timed out** or **Couldn't connect**, with how long it took.

Three tabs:

- **Body**: the response itself.
- **Headers**: every response header.
- **Cookies**: the cookies the server set.

## Body Views

- **JSON** is formatted for reading.
- **HTML** has **Source** and **Preview**.
- **Images** (PNG, JPEG, GIF, WebP, BMP and SVG) are shown as pictures.
- **Other files**, such as PDFs and archives, offer **Save as…** and **View as hex**.

## Server-sent Events

When a server streams events (`text/event-stream`), they appear live as they arrive, with a count in the status line. Switch between **Events** and **Raw**. Press `Ctrl+.` (`Cmd+.`) to stop the stream.
