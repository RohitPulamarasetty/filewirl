#!/bin/bash
# Local development bundle only: ad-hoc signing, no installer or notarization.
set -euo pipefail
if [[ $(uname -s) != Darwin || ( $# != 1 && $# != 2 ) ]]; then
  echo 'Usage (macOS): scripts/build-studio-macos.sh OUTPUT_DIRECTORY [PDF_PACK_DIRECTORY]' >&2
  exit 2
fi
ROOT=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$1"
DEST=$(cd "$1" && pwd)
if [[ "$DEST" == "$ROOT" || "$DEST" == "$ROOT/"* || -e "$DEST/Filewirl Studio.app" || -e "$DEST/web" ]]; then
  echo 'Choose a fresh output directory outside the source checkout.' >&2
  exit 2
fi
cd "$ROOT"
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
export TAURI_CONFIG
TAURI_CONFIG=$(python3 -c 'import json,sys; print(json.dumps({"build":{"frontendDist":sys.argv[1]}}))' "$DEST/web")
npm ci --prefix apps/studio --ignore-scripts --no-audit --no-fund
python3 scripts/collect-web-notices.py --check
npm run check --prefix apps/studio
npm run build --prefix apps/studio -- --outDir "$DEST/web"
cargo build --locked --release -p filewirl-cli
cargo build --locked --release --manifest-path apps/studio/src-tauri/Cargo.toml
STAGE=$(mktemp -d "$DEST/.studio-build.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/Filewirl Studio.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$CARGO_TARGET_DIR/release/filewirl-studio" "$APP/Contents/MacOS/"
cp "$CARGO_TARGET_DIR/release/filewirl" "$APP/Contents/MacOS/filewirl-engine"
cp assets/brand/filewirl.icns "$APP/Contents/Resources/"
cp LICENSE NOTICE assets/BRANDING.md assets/licenses/RUST-NOTICES.txt \
  assets/licenses/STUDIO-RUST-NOTICES.txt assets/licenses/STUDIO-WEB-NOTICES.txt "$APP/Contents/Resources/"
if [[ $# == 2 ]]; then
  python3 scripts/stage-pdf-pack.py "$FILEWIRL_PDF_PACK" "$APP/Contents/Resources/Engines/qpdf" > "$APP/Contents/Resources/PDF-NOTICES.txt"
  xcrun swiftc -swift-version 6 -warnings-as-errors -O -target "$(uname -m)-apple-macos13.0" apps/macos/Helpers/PDFCheck.swift -o "$APP/Contents/MacOS/filewirl-pdf-check"
  codesign --force --sign - "$APP/Contents/MacOS/filewirl-pdf-check"
  "$APP/Contents/MacOS/filewirl-engine" capabilities | python3 -c 'import json,sys; assert json.load(sys.stdin)["pdf"]["installed"], "PDF engine bundle did not validate"'
fi
python3 - "$APP/Contents/Info.plist" <<'PY'
import plistlib, sys
from pathlib import Path
info = {
    "CFBundleIdentifier": "io.github.rohitpulamarasetty.filewirl.studio.dev",
    "CFBundleExecutable": "filewirl-studio", "CFBundleName": "Filewirl Studio",
    "CFBundlePackageType": "APPL", "CFBundleVersion": "1",
    "CFBundleShortVersionString": "0.1.0", "CFBundleIconFile": "filewirl.icns",
    "LSMinimumSystemVersion": "13.0", "LSMultipleInstancesProhibited": True,
    "NSHighResolutionCapable": True, "NSPrincipalClass": "NSApplication",
    "NSHumanReadableCopyright": "Copyright © 2026 Rohit Kumar Pulamarasetty.",
}
Path(sys.argv[1]).write_bytes(plistlib.dumps(info))
PY
codesign --force --sign - "$APP/Contents/MacOS/filewirl-engine"
codesign --force --sign - "$APP"
codesign --verify --strict --verbose=2 "$APP"
if [[ -d apps/studio/src-tauri/gen ]]; then
  mv apps/studio/src-tauri/gen "$DEST/generated-schemas"
fi
mv "$APP" "$DEST/Filewirl Studio.app"
printf 'Development Studio: %s\n' "$DEST/Filewirl Studio.app"
