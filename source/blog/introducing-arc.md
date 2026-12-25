---
title: Introducing Arc
date: 2026-12-25
summary: Arc is a fast, open source API client that your coding agent can drive. Version 0.1.1 is out now for Windows, macOS and Linux.
picture: arc
---

Today I'm sharing Arc, a desktop app for building and sending API requests, by hand or with your coding agent. It's open source under Apache 2.0, it runs on Windows, macOS and Linux, and version 0.1.1 is [ready to download](./#download).

## Why another API client?

I wanted three things from the tool I use to poke at APIs, and I couldn't find them in one place.

**It should be fast.** Most API clients today are web apps in a browser shell. They take seconds to open and hundreds of megabytes to sit idle, and they slow down on exactly the big responses you most want to read.

**It should be mine.** My requests are files I wrote. I don't want an account, a cloud sync or a login screen between me and them.

**It should work with my agent.** Coding agents now write most of the code that calls our APIs. They should be able to use the same requests, environments and tools I do, without me copying things back and forth.

## Your agent can drive it

Arc has an agent panel built in. Pick an agent, install it inside Arc and start a chat. It works with the agents you already use, through the Agent Client Protocol: Claude Agent, Codex, GitHub Copilot and Cursor, plus many more from the ACP Registry, like Gemini CLI, OpenCode, goose and Cline.

The agent works in the same tabs, folders and environments you do, and Arc stands between it and anything that matters:

- **It asks before it acts.** Reading runs right away. Sending a request that can change data, sending to a different host, saving, deleting and stress tests all wait for your yes.
- **You can watch it work.** Edits appear live in your tabs and stay unsaved until you save them.
- **Secrets stay hidden.** Agents see variable names like `{{token}}`, never their values, and passwords, tokens, API keys and cookie values reach them as `<hidden by Arc>`.

## Fast, because it's native

Arc is written in Rust and draws its window on the GPU with GPUI, the UI framework behind the Zed editor. It runs as one program.

I measured it against Postman, Insomnia, Bruno, Yaak and Hoppscotch on the same Windows machine, on GitHub, with public scripts:

| | Arc 0.1.1 | The others |
|---|---|---|
| Ready after launch | 0.45 s | 1.48 s to 4.36 s |
| Memory after launch | 40 MB | 272 MB to 668 MB |
| Processes | 1 | 4 to 9 |
| Peak memory with a 50 MB response | 199 MB | 347 MB to 3.39 GB |

Large responses were the hardest part, and I'll write about them soon. Every number, and how to run it yourself, is on the [benchmarks page](benchmark).

## Plain files, no account

A workspace is a folder on your computer, and every request in it is a plain JSON file. Keep it in Git and share it the way you share code. Arc has a Git panel for that, and there is no Arc account to sign in to.

Arc also has no telemetry. It doesn't count installs or watch what you do. The only numbers I see are GitHub's download counts.

## Everything else

- **Stress tests.** Send a request many times a second and watch how your server copes, as the answers come in.
- **Import.** Bring in Postman collections and environments, or OpenAPI and Swagger files.
- **cURL in, code out.** Paste a cURL command to fill in a request, and copy any request as cURL, fetch, axios, Python or Rust.
- **Environments.** Variables like `{{token}}`, switched in one step.
- **Keyboard first.** Every action has a shortcut, and you can change them.
- **Signed updates.** Arc updates itself, asks before it restarts, and refuses any update that isn't signed with Arc's key.

## What's next

Scripts, WebSockets and response history are next on the [roadmap](./#roadmap). Arc is young, so I'd love to hear what's missing, what's slow and what breaks. [Open an issue](https://github.com/Muhammad-Owais-Warsi/arc/issues), or send a pull request.

[Download Arc](./#download), and thank you for trying it.
