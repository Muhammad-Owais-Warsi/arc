#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."

version="$1"
stage="$(mktemp -d)"
bundle="$stage/Arc API Client.app"
app="$bundle/Contents"
icons="$stage/Arc.iconset"

mkdir -p "$app/MacOS" "$app/Resources" "$icons" dist
lipo -create -output "$app/MacOS/arc" \
    target/aarch64-apple-darwin/release/arc \
    target/x86_64-apple-darwin/release/arc
sed "s/VERSION/$version/" installer/mac/Info.plist > "$app/Info.plist"
cp LICENSE CREDITS.md dist/LIBRARY-LICENSES.txt "$app/Resources/"

for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/logo/app-icon.png --out "$icons/icon_${size}x${size}.png" > /dev/null
    double=$((size * 2))
    sips -z "$double" "$double" assets/logo/app-icon.png --out "$icons/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$icons" -o "$app/Resources/Arc.icns"
rm -r "$icons"

codesign --force --deep --sign - "$bundle"
ln -s /Applications "$stage/Applications"
room="$(( $(du -sm "$stage" | cut -f1) * 13 / 10 + 32 ))m"
hdiutil create -volname Arc -srcfolder "$stage" -fs HFS+ -size "$room" -ov -format UDZO "dist/Arc-macos.dmg"
