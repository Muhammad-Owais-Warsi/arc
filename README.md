# Arc

[Website](https://muhammad-owais-warsi.github.io/arc/) · [Report an issue](https://github.com/Muhammad-Owais-Warsi/arc/issues) · [Brand kit](https://muhammad-owais-warsi.github.io/arc/#brand)

Welcome to Arc, a fast desktop API client that your coding agent can drive. Build and send requests yourself, or ask your agent and watch it work in your own tabs.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/screenshot-dark.png">
  <img src="assets/readme/screenshot-light.png" alt="Arc with a request open. The agent has filled in the body and asks before sending it.">
</picture>

---

### What you can do

- **Work with your agent.** Use Claude Agent, Codex, GitHub Copilot, Gemini CLI, OpenCode and others through the [Agent Client Protocol](https://agentclientprotocol.com).
- **Stay in charge.** The agent asks before it sends anything that can change data, reaches a new host, saves or deletes.
- **Keep secrets hidden.** Agents see variable names like `{{token}}`, and Arc masks the passwords and tokens it recognises.
- **Stress test an endpoint.** Choose a rate and a duration, then see response times, failures and every result.
- **Move in and out easily.** Paste a cURL command to fill in a request, or copy any request out as code.

### Installation

There is no download yet. For now, build Arc yourself with the [Rust toolchain](https://rustup.rs):

```bash
git clone https://github.com/Muhammad-Owais-Warsi/arc
cd arc
cargo run --release
```

On Ubuntu and Debian, install these first:

```bash
sudo apt install libasound2-dev libfontconfig-dev libwayland-dev libx11-xcb-dev libxkbcommon-dev libxkbcommon-x11-dev libzstd-dev
```

### Video

Made by [Mohd Anas](https://x.com/mdanassaif). Thank you, Anas!

https://github.com/user-attachments/assets/06784f78-1d40-4d49-bde4-eb128138f3a3

### Credits

Arc's design is inspired by [Zed](https://zed.dev), and it's built with [GPUI](https://gpui.rs), Zed's UI framework. Arc is an independent project and isn't made or endorsed by Zed Industries. [CREDITS.md](CREDITS.md) lists everyone whose work Arc uses.

### Licensing

Arc is open source under the [Apache License 2.0](LICENSE). The libraries it uses have [their own licenses](https://muhammad-owais-warsi.github.io/arc/#licenses).
