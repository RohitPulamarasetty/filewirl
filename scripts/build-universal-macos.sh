#!/bin/bash
# Combine a freshly tested native bundle with the other architecture from this checkout.
set -euo pipefail
if [[ $(uname -s) != Darwin || $# != 2 ]]; then
  echo 'Usage (macOS): scripts/build-universal-macos.sh NATIVE_APP OUTPUT_DIRECTORY' >&2
  exit 2
fi
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SOURCE=$(cd "$1" && pwd)
codesign --verify --deep --strict "$SOURCE"
DEST=$(python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$2")
if [[ "$DEST" == "$ROOT" || "$DEST" == "$ROOT/"* || "$DEST" == "$SOURCE" || "$DEST" == "$SOURCE/"* || -e "$DEST/Filewirl.app" ]]; then
  echo 'Choose a fresh output directory outside the checkout.' >&2
  exit 2
fi
NATIVE=$(uname -m)
if [[ "$NATIVE" == arm64 ]] && ! command -v nasm >/dev/null; then
  # The AV1 decoder used for AVIF builds x86-64 assembly with NASM.
  echo 'Install NASM to build the Intel half (for example: brew install nasm).' >&2
  exit 2
fi
mkdir -p "$DEST"
OTHER=x86_64
if [[ "$NATIVE" == x86_64 ]]; then OTHER=arm64; fi
TARGET=x86_64-apple-darwin
if [[ "$OTHER" == arm64 ]]; then TARGET=aarch64-apple-darwin; fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Library/Caches/Filewirl/rust-target}"
CARGO_TARGET_DIR=$(python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$CARGO_TARGET_DIR")
if [[ "$CARGO_TARGET_DIR" == "$ROOT" || "$CARGO_TARGET_DIR" == "$ROOT/"* || "$CARGO_TARGET_DIR" == "$SOURCE" || "$CARGO_TARGET_DIR" == "$SOURCE/"* ]]; then
  echo 'Keep the compiler cache outside the checkout and input application.' >&2
  exit 2
fi
cd "$ROOT"
rustup target add "$TARGET"
cargo build --release --locked --target "$TARGET" -p filewirl-cli
# The caller must retain the freshly built native frontend used by the input bundle.
FRONTEND="${FILEWIRL_STUDIO_WEB:-$ROOT/apps/studio/dist}"
FRONTEND=$(python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$FRONTEND")
export TAURI_CONFIG
TAURI_CONFIG=$(python3 -c 'import json,sys; print(json.dumps({"build":{"frontendDist":sys.argv[1]}}))' "$FRONTEND")
cargo build --release --locked --target "$TARGET" --manifest-path apps/studio/src-tauri/Cargo.toml
WORK=$(mktemp -d "$DEST/.universal-build.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/Filewirl.app"
ditto "$SOURCE" "$APP"
xcrun swiftc -Osize -swift-version 6 -warnings-as-errors -target "$OTHER-apple-macos13.0" \
  apps/macos/Sources/*.swift -o "$WORK/Filewirl-other"
lipo -create "$SOURCE/Contents/MacOS/Filewirl" "$WORK/Filewirl-other" -output "$APP/Contents/MacOS/Filewirl"
lipo -create "$SOURCE/Contents/MacOS/filewirl-engine" "$CARGO_TARGET_DIR/$TARGET/release/filewirl" -output "$APP/Contents/MacOS/filewirl-engine"
if [[ -f "$SOURCE/Contents/MacOS/filewirl-media" ]]; then
  # Built by FILEWIRL_MEDIA_ARCH=<other> scripts/build-media-engine.sh, same profile.
  OTHER_ENGINE="${FILEWIRL_MEDIA_ENGINE_OTHER_DIR:?Set it to a $OTHER media engine build}"
  cmp "$OTHER_ENGINE/licenses/PROFILE.txt" "$SOURCE/Contents/Resources/media-licenses/PROFILE.txt"
  lipo "$OTHER_ENGINE/filewirl-media" -verify_arch "$OTHER"
  lipo -create "$SOURCE/Contents/MacOS/filewirl-media" "$OTHER_ENGINE/filewirl-media" -output "$APP/Contents/MacOS/filewirl-media"
  codesign --force --sign - "$APP/Contents/MacOS/filewirl-media"
fi
STUDIO="Contents/Resources/Filewirl Studio.app"
lipo -create "$SOURCE/$STUDIO/Contents/MacOS/filewirl-studio" "$CARGO_TARGET_DIR/$TARGET/release/filewirl-studio" -output "$APP/$STUDIO/Contents/MacOS/filewirl-studio"
codesign --force --sign - "$APP/Contents/MacOS/filewirl-engine"
codesign --force --sign - "$APP/$STUDIO"
codesign --force --sign - "$APP"
codesign --verify --deep --strict "$APP"
python3 - "$APP" "$DEST/Filewirl.app" <<'PY'
import ctypes, os, sys
libc = ctypes.CDLL(None, use_errno=True)
rename = libc.renamex_np
rename.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
rename.restype = ctypes.c_int
if rename(os.fsencode(sys.argv[1]), os.fsencode(sys.argv[2]), 4):
    code = ctypes.get_errno()
    raise OSError(code, os.strerror(code))
PY
printf 'Universal development bundle: %s\n' "$DEST/Filewirl.app"
