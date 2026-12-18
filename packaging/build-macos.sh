#!/usr/bin/env bash
# Build the Mac release on a Mac: a Universal app (Apple Silicon + Intel) in a .dmg.
#   dist/HorizonBreaker2-<version>-macOS.dmg
# Needs Xcode's command-line tools and rustup. The app is ad-hoc signed only (no
# Apple Developer ID), so the first launch needs System Settings > Privacy & Security >
# Open Anyway (right-click > Open stopped working in macOS 15).
# GitHub Actions runs this for every v* tag (.github/workflows/macos.yml).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP=target/mac/Horizon\ Breaker\ 2.app
DMG=dist/HorizonBreaker2-$VERSION-macOS.dmg
export MACOSX_DEPLOYMENT_TARGET=11.0

rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin

rm -rf target/mac && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" dist
lipo -create -output "$APP/Contents/MacOS/horizon-breaker-2" \
  target/aarch64-apple-darwin/release/horizon-breaker-2 target/x86_64-apple-darwin/release/horizon-breaker-2
sed "s/@VERSION@/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
cp LICENSE "$APP/Contents/Resources/"

# icon: every size the .icns wants, scaled from the 256 px artwork
ICONSET=target/mac/HorizonBreaker2.iconset
mkdir -p "$ICONSET"
for s in 16 32 128 256; do
  sips -z $s $s packaging/horizon-breaker-2.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d packaging/horizon-breaker-2.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/HorizonBreaker2.icns"

# ad-hoc signature (Apple Silicon will not run an unsigned binary)
codesign --force --deep --sign - "$APP"
codesign --verify --deep "$APP"

# disk image: the app plus a shortcut to Applications to drag it onto
STAGE=target/mac/dmg
rm -rf "$STAGE" && mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "Horizon Breaker 2" -srcfolder "$STAGE" -format UDZO -fs HFS+ "$DMG" >/dev/null
lipo -info "$APP/Contents/MacOS/horizon-breaker-2"
echo "built $DMG"
