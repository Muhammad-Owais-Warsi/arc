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

### Benchmarks

Arc 0.1.1 against other API clients on the same Windows machine:

| | Arc | Others |
|---|---|---|
| Ready after launch | 0.45 s | 1.48 s to 4.36 s |
| Memory after launch | 40 MB | 272 MB to 668 MB |
| Install size | 62 MB | 66 MB to 1.81 GB |
| Peak memory with a 50 MB response | 199 MB | 347 MB to 3.39 GB |

[See every number](https://muhammad-owais-warsi.github.io/arc/benchmark), or [run it yourself](bench/README.md).

### Building Arc

With [Rust](https://rustup.rs) installed:

```bash
git clone https://github.com/Muhammad-Owais-Warsi/arc
cd arc
cargo run --release
```

On Linux, install the system libraries listed in the [build workflow](.github/workflows/builds.yml) first.

### Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for ways to help with Arc.

### Licensing

Arc is licensed under [Apache 2.0](LICENSE). Its design is inspired by [Zed](https://zed.dev), and [CREDITS.md](CREDITS.md) lists everyone whose work it uses.
