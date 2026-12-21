# Arc

[![Arc](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/Muhammad-Owais-Warsi/arc/master/assets/badge/v0.json)](https://muhammad-owais-warsi.github.io/arc/)
[![Builds](https://github.com/Muhammad-Owais-Warsi/arc/actions/workflows/builds.yml/badge.svg)](https://github.com/Muhammad-Owais-Warsi/arc/actions/workflows/builds.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)

Welcome to Arc, a fast desktop API client that your coding agent can drive.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/screenshot-dark.png">
  <img src="assets/readme/screenshot-light.png" alt="Arc screenshot">
</picture>

---

### Installation

[Download Arc](https://muhammad-owais-warsi.github.io/arc/#download) for Windows or macOS. On Linux, run:

```bash
curl -fsSL https://muhammad-owais-warsi.github.io/arc/install.sh | sh
```

Arc updates itself after that.

### Building Arc

With [Rust](https://rustup.rs) installed:

```bash
git clone https://github.com/Muhammad-Owais-Warsi/arc
cd arc
cargo run --release
```

On Linux, install the system libraries listed in the [build workflow](.github/workflows/builds.yml) first.

### Importing from Postman

Use **Import From → Postman** in the Arc menu, or drop the exported files onto the file panel. [docs/postman-import.md](docs/postman-import.md) lists what comes over and what isn't supported yet.

### Video

Made by [Mohd Anas](https://x.com/mdanassaif).

https://github.com/user-attachments/assets/06784f78-1d40-4d49-bde4-eb128138f3a3

### Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for ways to help with Arc.

### Licensing

Arc is licensed under [Apache 2.0](LICENSE). Its design is inspired by [Zed](https://zed.dev), and [CREDITS.md](CREDITS.md) lists everyone whose work it uses.
