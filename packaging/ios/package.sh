#!/usr/bin/env bash
# Builds WordCraft for iPhone and iPad and packs an unsigned .ipa into $DIST.
#
# Runs on macOS with Xcode (the iPhoneOS SDK) and the Rust target aarch64-apple-ios. The .ipa is not
# signed: install it with a sideloading tool (AltStore, SideStore, Sideloadly), which signs it with
# your Apple ID, or sign it yourself with a development profile.
#
# Usage: packaging/ios/package.sh
set -euo pipefail
. "$(dirname "$0")/../env.sh"

TARGET=aarch64-apple-ios
SHORT_VERSION="${VERSION%%[-+]*}"
BUILD="${GITHUB_RUN_NUMBER:-1}"
export IPHONEOS_DEPLOYMENT_TARGET=15.0

cargo build --release --locked --target "$TARGET" -p wordcraft-ios

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/Payload/WordCraft.app"
mkdir -p "$APP"
cp "$CARGO_TARGET_DIR/$TARGET/release/wordcraft-ios" "$APP/wordcraft-ios"
strip -x "$APP/wordcraft-ios" || true
sed -e "s/@SHORT_VERSION@/$SHORT_VERSION/g" -e "s/@BUILD@/$BUILD/g" "$ROOT/packaging/ios/Info.plist.in" > "$APP/Info.plist"
plutil -convert binary1 "$APP/Info.plist"
printf 'APPL????' > "$APP/PkgInfo"

# Home-screen icons from the app icon (no asset catalog: CFBundleIconFiles names these).
SRC="$ROOT/assets/app-icon/wordcraft-1024.png"
icon() { sips -z "$2" "$2" "$SRC" --out "$APP/$1" > /dev/null; }
icon AppIcon60x60@2x.png 120
icon AppIcon60x60@3x.png 180
icon AppIcon76x76@2x~ipad.png 152

IPA="$DIST/WordCraft-$VERSION-ios-unsigned.ipa"
rm -f "$IPA"
(cd "$WORK" && zip -qry "$IPA" Payload)
echo "$IPA"
