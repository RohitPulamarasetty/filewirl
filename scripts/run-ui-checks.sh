#!/bin/bash
# Runs the interface checks side by side against one built Studio.
#
#   scripts/run-ui-checks.sh LOG_DIRECTORY [CHECK...]
#
# Without names it runs every check except the long screen sweep
# (check-tool-screens.mjs). FILEWIRL_CHECK_JOBS sets how many run at once
# (default 3, which suits a computer with 8 GB). Exits 1 when any check fails.
set -euo pipefail
cd "$(dirname "$0")/.."
LOGS=${1:?Usage: scripts/run-ui-checks.sh LOG_DIRECTORY [CHECK...]}
shift
mkdir -p "$LOGS"
if (( $# == 0 )); then
  # shellcheck disable=SC2046 # file names here hold no spaces
  set -- $(grep -l FILEWIRL_STUDIO_WEB scripts/check-*.mjs | grep -v check-tool-screens | sed 's#scripts/##; s#\.mjs##')
fi
[[ -f "${FILEWIRL_STUDIO_WEB:-apps/studio/dist}/index.html" ]] || { echo 'Build Studio first: npm run build --prefix apps/studio' >&2; exit 2; }
export LOGS
# shellcheck disable=SC2016 # expanded by the inner shell
printf '%s\n' "$@" | xargs -n 1 -P "${FILEWIRL_CHECK_JOBS:-3}" bash -c '
  began=$SECONDS
  if node "scripts/$1.mjs" > "$LOGS/$1.log" 2>&1; then echo "pass  $1  $((SECONDS - began))s"
  else echo "FAIL  $1  $((SECONDS - began))s  $LOGS/$1.log"; exit 1; fi' check
