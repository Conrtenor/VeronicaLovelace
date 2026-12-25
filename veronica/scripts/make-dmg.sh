#!/bin/bash
# Packs dist/Veronica.app into dist/Veronica-<version>.dmg, for the release page. Run make-app.sh before.
set -euo pipefail
cd "$(dirname "$0")/.."
app=dist/Veronica.app
codesign --verify --deep --strict "$app"
version="$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$app/Contents/Info.plist")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
ditto "$app" "$work/Veronica/Veronica.app"
# To drag it there.
ln -s /Applications "$work/Veronica/Applications"
hdiutil create -quiet -ov -fs APFS -format ULFO -volname Veronica -srcfolder "$work/Veronica" "dist/Veronica-$version.dmg"
echo "Packed dist/Veronica-$version.dmg"
shasum -a 256 "dist/Veronica-$version.dmg"
