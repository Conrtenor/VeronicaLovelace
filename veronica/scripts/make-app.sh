#!/bin/bash
# Builds and signs dist/Veronica.app.
set -euo pipefail
cd "$(dirname "$0")/.."

# A fixed certificate, because macOS ties the permissions you give to it.
# Without one it would forget them after every build.
if ! security find-identity -p codesigning | grep -q '"Enchant Dev"'; then
  echo 'The "Enchant Dev" certificate is missing. Run scripts/make-certificate.sh once, then try again.' >&2
  exit 1
fi

export MACOSX_DEPLOYMENT_TARGET=15.0
# Without this the app would have the name of your user in it, from the paths of the source.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/home"
cargo build --release -p enchant-mac
app=dist/Veronica.app
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp scripts/{get-model,serve-model,serve-ears}.sh ../LICENSE ../NOTICE THIRD-PARTY.txt "$app/Contents/Resources/"
# The icon in layers of glass, and a flat one for older versions of macOS. Both come from scripts/make-icon.sh.
cp crates/enchant-mac/icon/Assets.car crates/enchant-mac/icon/Veronica.icns "$app/Contents/Resources/"
cp target/release/veronica "$app/Contents/MacOS/veronica"
# The reader needs macOS 26. On an older one Veronica answers questions with its own model.
swiftc -O -swift-version 5 -target "$(uname -m)-apple-macos26.0" crates/enchant-mac/reader/main.swift \
  -o "$app/Contents/MacOS/veronica-reader"
# The same for the ears. Without them you can only type.
swiftc -O -swift-version 5 -target "$(uname -m)-apple-macos26.0" crates/enchant-mac/ears/main.swift \
  -o "$app/Contents/MacOS/veronica-ears"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>os.enchant.veronica</string>
  <key>CFBundleName</key><string>Veronica</string>
  <key>CFBundleExecutable</key><string>veronica</string>
  <key>CFBundleIconFile</key><string>Veronica</string>
  <key>CFBundleIconName</key><string>Veronica</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHumanReadableCopyright</key><string>Veronica Lovelace. Copyright 2026 Mert Kurhan. Apache License 2.0.</string>
  <key>NSMicrophoneUsageDescription</key>
  <string>So that you can tell Veronica what to do. What you say stays on this Mac, and no sound is kept.</string>
  <key>NSSpeechRecognitionUsageDescription</key>
  <string>So that Veronica understands what you say. This happens on this Mac.</string>
</dict>
</plist>
PLIST
codesign --force --sign "Enchant Dev" "$app/Contents/MacOS/veronica-reader"
codesign --force --sign "Enchant Dev" "$app/Contents/MacOS/veronica-ears"
codesign --force --sign "Enchant Dev" "$app"
# So that Finder looks at the icon again.
touch "$app"
echo "Built $app, version $version"
