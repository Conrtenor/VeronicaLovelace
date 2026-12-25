#!/bin/bash
# Turns crates/enchant-mac/icon/Veronica.icon into the two files that make-app.sh puts into the app. Only needed after you
# changed the icon, which you do with Icon Composer. Needs the whole Xcode 26 or newer, not only its command line tools.
set -euo pipefail
cd "$(dirname "$0")/../crates/enchant-mac/icon"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
xcrun actool Veronica.icon --compile "$work" --app-icon Veronica --platform macosx --minimum-deployment-target 15.0 \
  --output-partial-info-plist "$work/Info.plist" --errors --warnings >"$work/log" || { cat "$work/log" >&2; exit 1; }
cp "$work/Assets.car" "$work/Veronica.icns" .
echo "Made Assets.car (macOS 26 and newer) and Veronica.icns (older ones)"
