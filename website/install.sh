#!/bin/sh
# Filewirl installer for macOS.
#
# Run:  curl -fsSL https://filewirl.vercel.app/install.sh | sh
#
# Why this exists: the preview is not notarized by Apple (that needs a paid
# developer account), so a DMG downloaded in a browser opens with a warning. A file
# fetched by curl is not flagged by the browser, so macOS opens the app straight
# away. This script only does what you would do by hand: it downloads the release
# DMG from GitHub, checks it against the published SHA256SUMS.txt, copies
# Filewirl.app into Applications and opens it. Nothing else is installed, and nothing
# is sent anywhere. Read it before running it; it is short.
#
# Options (environment): FILEWIRL_INSTALL_DIR=/some/folder   FILEWIRL_NO_OPEN=1
set -eu

VERSION="0.3.0"
REPO="RohitPulamarasetty/filewirl"
DMG="Filewirl-${VERSION}-macos-universal.dmg"
BASE="https://github.com/${REPO}/releases/download/v${VERSION}"

say() { printf '%s\n' "$*"; }
die() { printf 'Filewirl installer: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = "Darwin" ] || die "this installer is for macOS. Other systems: https://filewirl.vercel.app/download"
major=$(sw_vers -productVersion | cut -d. -f1)
[ "$major" -ge 13 ] || die "Filewirl needs macOS 13 or later (this Mac has $(sw_vers -productVersion))."
for tool in curl shasum hdiutil ditto; do
  command -v "$tool" >/dev/null 2>&1 || die "missing $tool"
done

# Applications for everyone, or your own Applications folder if that is not writable.
if [ -n "${FILEWIRL_INSTALL_DIR:-}" ]; then
  dest="$FILEWIRL_INSTALL_DIR"
elif [ -w /Applications ]; then
  dest="/Applications"
else
  dest="$HOME/Applications"
fi
mkdir -p "$dest"

work=$(mktemp -d "${TMPDIR:-/tmp}/filewirl-install.XXXXXX")
mounted=""
cleanup() {
  [ -z "$mounted" ] || hdiutil detach "$mounted" -quiet >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT INT TERM

say "Downloading Filewirl ${VERSION} (about 62 MB)..."
curl -fL --proto '=https' --tlsv1.2 --progress-bar -o "$work/$DMG" "$BASE/$DMG" || die "the download failed. Check your connection and try again."
curl -fsSL --proto '=https' --tlsv1.2 -o "$work/SHA256SUMS.txt" "$BASE/SHA256SUMS.txt" || die "could not fetch the checksums."

say "Checking the download..."
expected=$(awk -v f="$DMG" '$2 == f || $2 == "*" f { print $1; exit }' "$work/SHA256SUMS.txt")
[ -n "$expected" ] || die "the release has no checksum for $DMG."
actual=$(shasum -a 256 "$work/$DMG" | awk '{print $1}')
[ "$expected" = "$actual" ] || die "the download does not match its published checksum. Nothing was installed."

mounted="$work/mount"
mkdir -p "$mounted"
hdiutil attach "$work/$DMG" -nobrowse -readonly -mountpoint "$mounted" -quiet >/dev/null || die "could not open the disk image."
[ -d "$mounted/Filewirl.app" ] || die "Filewirl.app is not in the disk image."

# Quit a running copy, then replace the old one without touching anything else.
osascript -e 'tell application id "io.github.rohitpulamarasetty.filewirl.dev" to quit' >/dev/null 2>&1 || true
say "Installing into $dest..."
ditto "$mounted/Filewirl.app" "$dest/.Filewirl.app.new"
rm -rf "$dest/Filewirl.app"
mv "$dest/.Filewirl.app.new" "$dest/Filewirl.app"
xattr -dr com.apple.quarantine "$dest/Filewirl.app" >/dev/null 2>&1 || true

say "Filewirl ${VERSION} is installed in $dest."
if [ -z "${FILEWIRL_NO_OPEN:-}" ]; then
  open "$dest/Filewirl.app"
fi
