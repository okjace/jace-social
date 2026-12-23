#!/usr/bin/env bash
# Linux packages from target/release/jace-social (or $BIN):
#   dist/jace-social-native-<version>-linux-x86_64.tar.gz   the binary, desktop file and icon
#   dist/JaceSocialNative-<version>-x86_64.AppImage         one file that runs anywhere
# The binary needs nothing but glibc: OpenGL, Wayland, X11 and D-Bus are loaded at run time.
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
BIN="${BIN:-target/release/jace-social}"
OUT=dist; mkdir -p "$OUT"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

# tar.gz
T="$STAGE/jace-social-native-$VERSION"
mkdir -p "$T"
install -m755 "$BIN" "$T/jace-social"
install -m644 packaging/linux/jace-social.desktop "$T/"
install -m644 assets/icon.png "$T/jace-social.png"
tar -C "$STAGE" -czf "$OUT/jace-social-native-$VERSION-linux-x86_64.tar.gz" "jace-social-native-$VERSION"

# AppImage
A="$STAGE/AppDir"
mkdir -p "$A/usr/bin" "$A/usr/share/applications" "$A/usr/share/icons/hicolor/512x512/apps"
install -m755 "$BIN" "$A/usr/bin/jace-social"
install -m644 packaging/linux/jace-social.desktop "$A/jace-social.desktop"
install -m644 packaging/linux/jace-social.desktop "$A/usr/share/applications/"
install -m644 assets/icon.png "$A/jace-social.png"
install -m644 assets/icon.png "$A/usr/share/icons/hicolor/512x512/apps/jace-social.png"
ln -sf jace-social.png "$A/.DirIcon"
ln -sf usr/bin/jace-social "$A/AppRun"
TOOL="${APPIMAGETOOL:-$STAGE/appimagetool}"
if [ ! -x "$TOOL" ]; then
  curl -sSL -o "$TOOL" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$TOOL"
fi
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream "$A" "$OUT/JaceSocialNative-$VERSION-x86_64.AppImage"
ls -l "$OUT"
