#!/bin/sh
set -eu

main() {
    if [ "$(uname -s)" != "Linux" ] || [ "$(uname -m)" != "x86_64" ]; then
        echo "This installs Arc on 64-bit Intel or AMD Linux. For other systems, see https://muhammad-owais-warsi.github.io/arc/#download" >&2
        exit 1
    fi
    folder="$(mktemp -d)"
    trap 'rm -rf "$folder"' EXIT
    package="https://github.com/Muhammad-Owais-Warsi/arc/releases/latest/download/Arc-linux-x64.tar.gz"
    echo "Downloading Arc"
    curl -fL --progress-bar "$package" -o "$folder/arc.tar.gz"
    tar -xzf "$folder/arc.tar.gz" -C "$folder"
    "$folder/Arc-linux-x64/install.sh"
}

main
