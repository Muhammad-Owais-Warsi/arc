#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."

version="$1"
name="Arc-$version-linux-x64"
stage="$(mktemp -d)/$name"

mkdir -p "$stage" dist
cp target/release/arc installer/linux/install.sh installer/linux/arc.desktop "$stage/"
cp LICENSE CREDITS.md dist/LIBRARY-LICENSES.txt "$stage/"
cp assets/logo/app-icon.svg "$stage/arc.svg"
chmod +x "$stage/install.sh"
cp target/release/arc "dist/arc-$version-linux-x86_64"
tar -czf "dist/$name.tar.gz" -C "$(dirname "$stage")" "$name"
