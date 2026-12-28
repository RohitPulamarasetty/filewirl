#!/bin/bash
# Installs test browsers on a build machine: scripts/ci-browser.sh BROWSER...
#
# "playwright install --with-deps" fetches Ubuntu packages straight from the nearest mirror and
# waits for it however slow it is: 41 minutes once, of the 60 a job has. Here the same packages
# come through ci-apt.sh, which changes to another server.
set -euo pipefail
(( $# )) || { echo 'Usage: scripts/ci-browser.sh BROWSER...' >&2; exit 2; }
cd "$(dirname "$0")/../website"
if [[ $(uname) == Linux ]]; then
  # Playwright looks the missing packages up in the package lists, so those come first.
  bash ../scripts/ci-apt.sh --no-install-recommends fonts-liberation
  # It ends with 1 when any are missing; whether the list could be read at all shows below.
  listed=$(npx playwright install-deps --dry-run "$@") || true
  echo "$listed"
  # shellcheck disable=SC2207 # package names hold no spaces
  missing=($(sed -nE 's/^ +([a-z0-9][a-z0-9.+-]*)$/\1/p' <<< "$listed"))
  if (( ${#missing[@]} )); then bash ../scripts/ci-apt.sh --no-install-recommends "${missing[@]}"; fi
  # Ends with 1 if any is still missing: a browser would lack a library, or draw other letters.
  npx playwright install-deps --dry-run "$@"
fi
npx playwright install "$@"
