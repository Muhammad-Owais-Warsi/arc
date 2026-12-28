# Importing

Arc imports Postman and Bruno collections with their environments, and OpenAPI files.

## How to Import

- Open the Arc menu and select **Import From**, then **Postman**, **Bruno** or **OpenAPI**.
- Or drop the files onto the file panel. A Bruno collection folder can be dropped as it is.
- Or ask your agent to import them.

You can pick several files at once. Open a workspace first.

## What You Get

- Each collection becomes a new folder named after it. If the name is taken, Arc adds `(2)`, so nothing is overwritten.
- Collection and folder variables stay on their folders. Each environment in the collection becomes an environment, with its values on the collection's folder. Pick one from the menu at the top of the window before sending. See [Variables & Environments](https://muhammad-owais-warsi.github.io/arc/docs/environments.md).
- When it's done, Arc lists what it imported and anything it left out.

## Supported Apps

| App | Status |
|---|---|
| Postman | Supported. See [Postman](https://muhammad-owais-warsi.github.io/arc/docs/postman.md). |
| Bruno | Supported. See [Bruno](https://muhammad-owais-warsi.github.io/arc/docs/bruno.md). |
| OpenAPI and Swagger | Supported. See [OpenAPI](https://muhammad-owais-warsi.github.io/arc/docs/openapi.md). |
| Insomnia, Hoppscotch, Thunder Client | [Planned](https://github.com/Muhammad-Owais-Warsi/arc/issues/87) |
