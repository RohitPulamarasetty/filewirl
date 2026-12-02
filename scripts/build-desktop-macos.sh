#!/bin/bash
# The menu-bar host embeds a separate, on-demand Studio and one shared worker.
set -euo pipefail
if [[ $(uname -s) != Darwin || ( $# != 1 && $# != 2 ) ]]; then
  echo 'Usage (macOS): scripts/build-desktop-macos.sh OUTPUT_DIRECTORY [PDF_PACK_DIRECTORY]' >&2
  exit 2
fi
ROOT=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$1"
DEST=$(cd "$1" && pwd)
if [[ "$DEST" == "$ROOT" || "$DEST" == "$ROOT/"* || -e "$DEST/Filewirl.app" || -e "$DEST/native" || -e "$DEST/studio" ]]; then
  echo 'Choose a fresh output directory outside the source checkout.' >&2
  exit 2
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$DEST/rust-target}"
CARGO_TARGET_DIR=$(python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$CARGO_TARGET_DIR")
if [[ "$CARGO_TARGET_DIR" == "$ROOT" || "$CARGO_TARGET_DIR" == "$ROOT/"* ]]; then
  echo 'CARGO_TARGET_DIR must be outside the source checkout.' >&2
  exit 2
fi
unset FILEWIRL_PDF_PACK
if [[ $# == 2 ]]; then
  FILEWIRL_PDF_PACK=$(python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$2")
  export FILEWIRL_PDF_PACK
fi
"$ROOT/scripts/build-macos.sh" "$DEST/native"
if [[ $# == 2 ]]; then
  "$ROOT/scripts/build-studio-macos.sh" "$DEST/studio" "$FILEWIRL_PDF_PACK"
else
  "$ROOT/scripts/build-studio-macos.sh" "$DEST/studio"
fi
APP="$DEST/native/Filewirl.app"
STUDIO="$APP/Contents/Resources/Filewirl Studio.app"
mv "$DEST/studio/Filewirl Studio.app" "$STUDIO"
rm "$STUDIO/Contents/MacOS/filewirl-engine"
if [[ $# == 2 ]]; then
  mv "$STUDIO/Contents/Resources/Engines" "$APP/Contents/Resources/"
  mv "$STUDIO/Contents/MacOS/filewirl-pdf-check" "$APP/Contents/MacOS/"
  cp "$STUDIO/Contents/Resources/PDF-NOTICES.txt" "$APP/Contents/Resources/"
  "$APP/Contents/MacOS/filewirl-engine" capabilities | python3 -c 'import json,sys; assert json.load(sys.stdin)["pdf"]["installed"], "Shared PDF engine did not validate"'
fi
# The menu-bar About action exposes the notices for the entire assembled app.
cat "$APP/Contents/Resources/RUST-NOTICES.txt" \
  "$STUDIO/Contents/Resources/STUDIO-RUST-NOTICES.txt" \
  "$STUDIO/Contents/Resources/STUDIO-WEB-NOTICES.txt" \
  > "$APP/Contents/Resources/THIRD-PARTY-NOTICES.txt"
if [[ $# == 2 ]]; then
  cat "$APP/Contents/Resources/PDF-NOTICES.txt" >> "$APP/Contents/Resources/THIRD-PARTY-NOTICES.txt"
fi
codesign --force --sign - "$STUDIO"
codesign --force --sign - "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"
mv "$APP" "$DEST/Filewirl.app"
printf 'Development desktop bundle: %s\n' "$DEST/Filewirl.app"
