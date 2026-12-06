#!/bin/bash
# Packages a built Filewirl.app as a signed update archive for Studio's updater.
#
#   scripts/package-update-macos.sh APP RELEASE OUTPUT_DIR PLATFORM...
#
# RELEASE is the version without a leading v (0.2.0-preview.1). PLATFORM names
# the feed entries the archive serves (darwin-aarch64, darwin-x86_64); a
# universal archive lists both and gets one signature per platform.
#
# Needs the `minisign` tool and, from the environment (never from the repo):
#   MINISIGN_SECRET_KEY_FILE   path to the update signing secret key
#   MINISIGN_PASSWORD          its password (read on stdin, never argv)
# Optional: FILEWIRL_SIGN_IDENTITY  codesign identity for an unstamped local build (default "-", ad hoc).
set -euo pipefail
if [[ $(uname -s) != Darwin || $# -lt 4 ]]; then
  echo 'Usage (macOS): scripts/package-update-macos.sh APP RELEASE OUTPUT_DIR PLATFORM...' >&2
  exit 2
fi
ROOT=$(cd "$(dirname "$0")/.." && pwd)
APP=$1; RELEASE=$2; OUT=$3; shift 3
: "${MINISIGN_SECRET_KEY_FILE:?Set MINISIGN_SECRET_KEY_FILE (a CI secret, never a repo file)}"
: "${MINISIGN_PASSWORD:?Set MINISIGN_PASSWORD}"
[[ -d "$APP/Contents" && "$APP" == *.app ]] || { echo "Not an app bundle: $APP" >&2; exit 2; }
[[ "$RELEASE" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || { echo "Bad release: $RELEASE" >&2; exit 2; }
python3 "$ROOT/scripts/version.py" check --release "$RELEASE"
for platform in "$@"; do
  [[ "$platform" == darwin-aarch64 || "$platform" == darwin-x86_64 ]] || { echo "Bad platform: $platform" >&2; exit 2; }
done
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
ARCHIVE="$OUT/Filewirl-$RELEASE-macos.app.tar.gz"
[[ ! -e "$ARCHIVE" ]] || { echo "Refusing to overwrite $ARCHIVE" >&2; exit 2; }
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
ditto "$APP" "$STAGE/Filewirl.app"
PLIST="$STAGE/Filewirl.app/Contents/Info.plist"
# The updater compares FilewirlRelease with the version in the feed before
# installing. A release build stamps it before Developer ID signing and
# notarization (changing it afterwards would void both); for a local build
# that has not been stamped, stamp and re-sign here.
if [[ $(plutil -extract FilewirlRelease raw -o - "$PLIST" 2>/dev/null || true) != "$RELEASE" ]]; then
  plutil -replace FilewirlRelease -string "$RELEASE" "$PLIST"
  codesign --force --deep --sign "${FILEWIRL_SIGN_IDENTITY:--}" "$STAGE/Filewirl.app"
fi
codesign --verify --deep --strict "$STAGE/Filewirl.app"
COPYFILE_DISABLE=1 tar -C "$STAGE" -czf "$ARCHIVE" Filewirl.app
for platform in "$@"; do
  printf '%s\n' "$MINISIGN_PASSWORD" | minisign -S -s "$MINISIGN_SECRET_KEY_FILE" \
    -m "$ARCHIVE" -x "$ARCHIVE.$platform.minisig" \
    -t "filewirl-update version=$RELEASE platform=$platform"
done
printf 'Update archive: %s\n' "$ARCHIVE"
