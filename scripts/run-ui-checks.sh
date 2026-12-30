#!/bin/bash
# Runs the interface checks side by side against one built Studio.
#
#   scripts/run-ui-checks.sh LOG_DIRECTORY [CHECK...]
#
# Without names it runs every app check except the long screen sweep
# (check-tool-screens.mjs); the website and release checks run on their
# own, and the two decoder checks need fixtures as arguments. A check that
# covers three browsers runs as three parts, and the
# long image workspace and Reset checks as four each, and the one that leaves every tool as three. FILEWIRL_CHECK_JOBS sets how many run at once
# (default 3, which suits a computer with 8 GB); FILEWIRL_CHECK_PART=1/2 runs every
# second one. The app draws with WebKit on
# macOS and Linux: run it again with FILEWIRL_TEST_BROWSER=webkit. Exits 1 when any check fails.
# FILEWIRL_ANSWER_DELAY=80 makes the stand-in engine and scrolling answer late, which shows a check that
# reads the screen too early and a screen that relies on an instant answer.
set -euo pipefail
cd "$(dirname "$0")/.."
LOGS=${1:?Usage: scripts/run-ui-checks.sh LOG_DIRECTORY [CHECK...]}
shift
mkdir -p "$LOGS"
if (( $# == 0 )); then
  # shellcheck disable=SC2046 # file names here hold no spaces
  set -- $(printf '%s\n' scripts/check-*.mjs | sed 's#scripts/##; s#\.mjs##' \
    | grep -vxE 'check-(tool-screens|release-claims|seo|site-discovery|site-domain|website|svg-decoder|animation-decoder)')
fi
[[ -f "${FILEWIRL_STUDIO_WEB:-apps/studio/dist}/index.html" ]] || { echo 'Build Studio first: npm run build --prefix apps/studio' >&2; exit 2; }
export LOGS
if [[ -n "${FILEWIRL_ANSWER_DELAY:-}" ]]; then export NODE_OPTIONS="${NODE_OPTIONS:-} --import $PWD/scripts/ui-slow-answers.mjs"; fi
# shellcheck disable=SC2016 # expanded by the inner shell
for c in "$@"; do
  if [[ $c == check-image-workspace ]]; then printf '%s\n' "$c@1160@light" "$c@1160@dark" "$c@1050@light" "$c@1050@dark"
  elif [[ $c == check-reset ]]; then printf '%s\n' "$c%1-4" "$c%2-4" "$c%3-4" "$c%4-4"
  elif [[ $c == check-visits ]]; then printf '%s\n' "$c%1-3" "$c%2-3" "$c%3-3"
  elif [[ -z "${FILEWIRL_TEST_BROWSER:-}" ]] && grep -q '\["chromium", "firefox", "webkit"\]' "scripts/$c.mjs"; then printf '%s\n' "$c:chromium" "$c:firefox" "$c:webkit"
  else echo "$c"; fi
done | awk -v part="${FILEWIRL_CHECK_PART:-1/1}" 'BEGIN { split(part, p, "/") } NR % p[2] == p[1] % p[2]' | xargs -n 1 -P "${FILEWIRL_CHECK_JOBS:-3}" bash -c '
  began=$SECONDS
  if [[ $1 == *:* ]]; then export FILEWIRL_TEST_BROWSER=${1#*:}; fi
  if [[ $1 == *@* ]]; then IFS=@ read -r _ FILEWIRL_UI_WIDTHS FILEWIRL_UI_THEMES <<< "$1"; export FILEWIRL_UI_WIDTHS FILEWIRL_UI_THEMES; fi
  if [[ $1 == *%* ]]; then FILEWIRL_PART=${1#*%}; export FILEWIRL_PART=${FILEWIRL_PART/-//}; fi
  if node "scripts/${1%%[:@%]*}.mjs" > "$LOGS/$1.log" 2>&1; then echo "pass  $1  $((SECONDS - began))s"
  else echo "FAIL  $1  $((SECONDS - began))s  $LOGS/$1.log"; exit 1; fi' check
