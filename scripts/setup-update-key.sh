#!/bin/bash
# For the repository owner, run by hand: creates the update signing key pair.
# The secret key stays outside the checkout; only the public key is written
# into the repository. minisign asks for the password itself.
# Usage: scripts/setup-update-key.sh [SECRET_KEY_PATH]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
KEY=${1:-$HOME/filewirl-update.key}
PUB="$ROOT/apps/studio/src-tauri/updater/filewirl-update.pub"
command -v minisign >/dev/null || { echo 'Install minisign first: brew install minisign' >&2; exit 1; }
[[ "$KEY" == /* ]] || { echo 'Give a full path for the secret key.' >&2; exit 2; }
case "$KEY" in "$ROOT"/*) echo 'Keep the secret key outside the repository.' >&2; exit 2 ;; esac
[[ ! -e "$KEY" ]] || { echo "$KEY already exists; it will not be replaced." >&2; exit 2; }
if python3 "$ROOT/scripts/check-update-key.py" >/dev/null 2>&1; then
  echo 'A public key is already committed. Rotating it needs a release signed with the old key.' >&2
  exit 2
fi
# Newer minisign versions need -E for the Ed25519 keys Studio verifies.
if minisign -h 2>&1 | grep -qE '(^|[[:space:]])-E([[:space:]]|$)'; then
  minisign -G -E -f -p "$PUB" -s "$KEY"
else
  minisign -G -f -p "$PUB" -s "$KEY"
fi
python3 "$ROOT/scripts/check-update-key.py"
cat <<NEXT

Next:
1. Back up "$KEY" and its password somewhere offline.
2. Add the two secrets (the second command asks for the password):
     gh secret set UPDATE_SIGNING_KEY < "$KEY"
     gh secret set UPDATE_SIGNING_PASSWORD
3. Commit apps/studio/src-tauri/updater/filewirl-update.pub (only that file).
NEXT
