#!/usr/bin/env bash
# macOS: one universal "Jace Social.app" (Apple silicon + Intel) in a .dmg, and the same .app
# zipped (what the app's updater downloads).
#   needs: rustup target add aarch64-apple-darwin x86_64-apple-darwin
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/dmg/Jace Social.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/jace-social" \
  target/aarch64-apple-darwin/release/jace-social target/x86_64-apple-darwin/release/jace-social
sed "s/@VERSION@/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
# the icon: every size from the 512 px PNG
ICONSET="$STAGE/icon.iconset"; mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z $s $s assets/icon.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2)); [ $d -le 512 ] && sips -z $d $d assets/icon.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
# ad-hoc signature (not notarized: first open is right-click -> Open)
codesign --force --deep --sign - "$APP"
mkdir -p dist
ditto -c -k --keepParent "$APP" "dist/JaceSocialNative-$VERSION-macos-universal.app.zip"
ln -s /Applications "$STAGE/dmg/Applications"
hdiutil create -volname "Jace Social" -srcfolder "$STAGE/dmg" -ov -format UDZO \
  "dist/JaceSocialNative-$VERSION-macos-universal.dmg"
ls -l dist
