#!/bin/bash
# Build, exercise and install one local app without retaining numbered bundles.
set -euo pipefail
if [[ $(uname -s) != Darwin || $# -gt 1 ]]; then
  echo 'Usage (macOS): scripts/refresh-desktop-macos.sh [DESTINATION.app]' >&2
  exit 2
fi
ROOT=$(cd "$(dirname "$0")/.." && pwd)
DESTINATION="${1:-$HOME/Applications/Filewirl.app}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Library/Caches/Filewirl/rust-target}"
WORK=$(mktemp -d "${TMPDIR:-/tmp}/filewirl-refresh.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
"$ROOT/scripts/build-desktop-macos.sh" "$WORK/desktop"
python3 "$ROOT/scripts/check-studio.py" "$WORK/desktop/Filewirl.app"
python3 "$ROOT/scripts/install-macos.py" "$WORK/desktop/Filewirl.app" \
  --destination "$DESTINATION" --start-at-login
