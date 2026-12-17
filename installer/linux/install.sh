#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"

program="$HOME/.local/lib/arc"
commands="$HOME/.local/bin"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
icons="$share/icons/hicolor/scalable/apps"
menu="$share/applications"
entry="$menu/arc-api-client.desktop"

if [ "${1:-}" = "--uninstall" ]; then
    rm -rf "$program"
    rm -f "$commands/arc" "$icons/arc-api-client.svg" "$entry"
    echo "Arc is removed. Your requests and settings are still on this computer."
    exit 0
fi

mkdir -p "$program" "$commands" "$icons" "$menu"
install -m 755 "$here/arc" "$program/arc"
install -m 755 "$here/install.sh" "$program/install.sh"
install -m 644 "$here/LICENSE" "$here/CREDITS.md" "$here/LIBRARY-LICENSES.txt" "$program/"
install -m 644 "$here/arc.svg" "$icons/arc-api-client.svg"
sed "s#ARC_PROGRAM#\"$program/arc\"#" "$here/arc.desktop" > "$entry"
ln -sf "$program/arc" "$commands/arc"

echo "Arc is installed. Open it from your apps, or run: $commands/arc"
echo "To remove it, run: $program/install.sh --uninstall"
