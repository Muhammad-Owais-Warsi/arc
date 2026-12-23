# Installing Arc

## Download Arc

### macOS

Get the latest build from the [download page](https://muhammad-owais-warsi.github.io/arc/#download). Open the disk image and drag Arc to Applications.

### Windows

Get the latest build from the [download page](https://muhammad-owais-warsi.github.io/arc/#download) and run the installer. It installs Arc for your user only, so it doesn't need administrator rights.

### Linux

The easiest way to install Arc is the installation script:

```
curl -fsSL https://muhammad-owais-warsi.github.io/arc/install.sh | sh
```

## System Requirements

### macOS

Arc requires macOS 11 (Big Sur) or later. One app runs on both Apple silicon and Intel Macs.

### Windows

Arc runs on 64-bit Windows 10 and later, on Intel and AMD processors.

### Linux

Arc supports 64-bit Intel and AMD (x86_64) processors.

### Web

Not supported.

## Build from Source

Arc is written in Rust. With Rust installed:

```
git clone https://github.com/Muhammad-Owais-Warsi/arc
cd arc
cargo run --release
```

Builds from source don't update themselves. A debug build (`cargo run`) keeps its own settings and workspaces, apart from an installed Arc.

> **Note**: Arc's installers aren't signed with Apple or Microsoft yet, so your computer may warn you the first time you open it. See [macOS](https://muhammad-owais-warsi.github.io/arc/docs/macos.md) and [Windows](https://muhammad-owais-warsi.github.io/arc/docs/windows.md).
