#!/bin/bash
# Developer ID signing, notarization and checks for the release app and disk image.
#
#   scripts/sign-macos.sh app APP           sign inside out, hardened runtime
#   scripts/sign-macos.sh image DMG         sign a disk image
#   scripts/sign-macos.sh notarize PATH     submit an app or DMG, then staple it
#   scripts/sign-macos.sh verify PATH       fail unless Gatekeeper would accept it
#
# APPLE_SIGNING_IDENTITY  "Developer ID Application: Name (TEAMID)"; "-" signs
#                         ad hoc, only to try the hardened runtime locally
# APPLE_NOTARY_PROFILE    notarytool keychain profile (xcrun notarytool store-credentials)
# APPLE_NOTARY_KEYCHAIN   optional keychain that holds the profile
#
# No entitlements are passed: every program is statically linked, WebKit runs its
# JIT in Apple's own process, and folder access comes from the system's prompts.
set -euo pipefail
if [[ $(uname -s) != Darwin || $# != 2 || ! -e "$2" ]]; then
  echo 'Usage (macOS): scripts/sign-macos.sh app|image|notarize|verify PATH' >&2
  exit 2
fi
COMMAND=$1
TARGET=$2

sign() {
  local stamp=--timestamp
  [[ "$APPLE_SIGNING_IDENTITY" == - ]] && stamp=--timestamp=none
  codesign --force --options runtime "$stamp" --sign "$APPLE_SIGNING_IDENTITY" "$1"
}

# Every program in the bundle, so a newly added helper cannot be forgotten.
programs() {
  find "$1" -type f -print0 | while IFS= read -r -d '' file; do
    if [[ $(file -b "$file") == *Mach-O* ]]; then printf '%s\n' "$file"; fi
  done
}

case "$COMMAND" in
  app)
    : "${APPLE_SIGNING_IDENTITY:?Set APPLE_SIGNING_IDENTITY}"
    programs "$TARGET" | while IFS= read -r file; do sign "$file"; done
    find "$TARGET/Contents" -name '*.app' -type d -prune -print0 | while IFS= read -r -d '' nested; do sign "$nested"; done
    sign "$TARGET"
    codesign --verify --deep --strict "$TARGET"
    ;;
  image)
    : "${APPLE_SIGNING_IDENTITY:?Set APPLE_SIGNING_IDENTITY}"
    codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$TARGET"
    ;;
  notarize)
    : "${APPLE_NOTARY_PROFILE:?Set APPLE_NOTARY_PROFILE}"
    WORK=$(mktemp -d)
    trap 'rm -rf "$WORK"' EXIT
    UPLOAD=$TARGET
    if [[ -d "$TARGET" ]]; then
      UPLOAD="$WORK/app.zip"
      ditto -c -k --keepParent "$TARGET" "$UPLOAD"
    fi
    AUTH=(--keychain-profile "$APPLE_NOTARY_PROFILE")
    [[ -n "${APPLE_NOTARY_KEYCHAIN:-}" ]] && AUTH+=(--keychain "$APPLE_NOTARY_KEYCHAIN")
    # A rejected build can still end the command successfully, so read the verdict.
    xcrun notarytool submit "$UPLOAD" "${AUTH[@]}" --wait --timeout 45m --output-format json > "$WORK/result.json" || true
    STATUS=$(plutil -extract status raw -o - "$WORK/result.json" 2>/dev/null || echo unknown)
    ID=$(plutil -extract id raw -o - "$WORK/result.json" 2>/dev/null || true)
    if [[ "$STATUS" != Accepted ]]; then
      echo "Apple did not accept $(basename "$TARGET"): $STATUS" >&2
      cat "$WORK/result.json" >&2
      if [[ -n "$ID" ]]; then xcrun notarytool log "$ID" "${AUTH[@]}" >&2 || true; fi
      exit 1
    fi
    xcrun stapler staple "$TARGET"
    ;;
  verify)
    details=$(codesign -dvv "$TARGET" 2>&1)
    grep -q '^Authority=Developer ID Application' <<<"$details" || { echo "Not signed with a Developer ID: $TARGET" >&2; exit 1; }
    if [[ -d "$TARGET" ]]; then
      codesign --verify --deep --strict "$TARGET"
      programs "$TARGET" | while IFS= read -r file; do
        info=$(codesign -dvv "$file" 2>&1)
        for wanted in 'flags=.*runtime' '^Authority=Developer ID Application' '^Timestamp='; do
          if ! grep -q "$wanted" <<<"$info"; then echo "Not fully signed ($wanted): $file" >&2; exit 1; fi
        done
      done
      xcrun stapler validate "$TARGET"
      spctl --assess --type execute --verbose=2 "$TARGET"
    else
      codesign --verify --strict "$TARGET"
      xcrun stapler validate "$TARGET"
      spctl --assess --type open --context context:primary-signature --verbose=2 "$TARGET"
    fi
    ;;
  *) echo "Unknown command: $COMMAND" >&2; exit 2 ;;
esac
