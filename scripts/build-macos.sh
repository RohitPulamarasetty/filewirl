#!/bin/bash
# Local development bundle. No installer, notarization or distribution signing.
set -euo pipefail
if [[ $(uname -s) != Darwin || $# != 1 ]]; then
  echo 'Usage (macOS): scripts/build-macos.sh OUTPUT_DIRECTORY' >&2
  exit 2
fi
ROOT=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$1"
DEST=$(cd "$1" && pwd)
if [[ "$DEST" == "$ROOT" || "$DEST" == "$ROOT/"* ]]; then
  echo 'Choose an output directory outside the source checkout.' >&2
  exit 2
fi
APP="$DEST/Filewirl.app"
if [[ -e "$APP" ]]; then
  echo 'Filewirl.app already exists. Choose a fresh output directory.' >&2
  exit 2
fi
cd "$ROOT"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$DEST/rust-target}"
cargo build --locked --release -p filewirl-cli
STAGE=$(mktemp -d "$DEST/.filewirl-build.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT
BUNDLE="$STAGE/Filewirl.app"
mkdir -p "$BUNDLE/Contents/MacOS" "$BUNDLE/Contents/Resources"
ARCH=$(uname -m)
xcrun swiftc -Osize -swift-version 6 -warnings-as-errors -target "$ARCH-apple-macos13.0" \
  apps/macos/Sources/*.swift -o "$BUNDLE/Contents/MacOS/Filewirl"
cp "$CARGO_TARGET_DIR/release/filewirl" "$BUNDLE/Contents/MacOS/filewirl-engine"
cp apps/macos/Info.plist "$BUNDLE/Contents/Info.plist"
cp assets/brand/filewirl-192.png "$BUNDLE/Contents/Resources/filewirl.png"
cp assets/brand/filewirl-template.png "$BUNDLE/Contents/Resources/filewirl-template.png"
cp assets/brand/filewirl.icns LICENSE NOTICE assets/BRANDING.md \
  assets/licenses/RUST-NOTICES.txt "$BUNDLE/Contents/Resources/"
# Optional media engine from scripts/build-media-engine.sh. Release builds leave
# it out until its redistribution review is done (assets/licenses/MEDIA-ENGINE.md).
if [[ -n "${FILEWIRL_MEDIA_ENGINE_DIR:-}" ]]; then
  # A release may only ever carry the open profile, judged by the program itself.
  if [[ -n "${FILEWIRL_RELEASE:-}" ]]; then
    python3 scripts/check-media-engine.py "$FILEWIRL_MEDIA_ENGINE_DIR/filewirl-media" open
  fi
  cp "$FILEWIRL_MEDIA_ENGINE_DIR/filewirl-media" "$BUNDLE/Contents/MacOS/filewirl-media"
  mkdir -p "$BUNDLE/Contents/Resources/media-licenses"
  cp "$FILEWIRL_MEDIA_ENGINE_DIR"/licenses/* assets/licenses/MEDIA-ENGINE.md \
    "$BUNDLE/Contents/Resources/media-licenses/"
  codesign --force --sign - "$BUNDLE/Contents/MacOS/filewirl-media"
fi
plutil -lint "$BUNDLE/Contents/Info.plist"
codesign --force --sign - "$BUNDLE/Contents/MacOS/filewirl-engine"
codesign --force --sign - "$BUNDLE"
codesign --verify --strict --verbose=2 "$BUNDLE"
mv "$BUNDLE" "$APP"
printf 'Development bundle (ad-hoc signed): %s\n' "$APP"
