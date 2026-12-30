#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
WORK=$(mktemp -d "${TMPDIR:-/tmp}/filewirl-native-tests.XXXXXX")
export FILEWIRL_TEST_RUN
FILEWIRL_TEST_RUN=$(uuidgen)
# Only this run's own, uniquely named test preference files are removed.
trap 'rm -rf "$WORK"; rm -f "$HOME/Library/Preferences/filewirl-appearance-tests-$FILEWIRL_TEST_RUN.plist" "$HOME/Library/Preferences/filewirl-quality-tests-$FILEWIRL_TEST_RUN.plist"' EXIT
xcrun swiftc -swift-version 6 -warnings-as-errors -target "$(uname -m)-apple-macos13.0" \
  apps/macos/Sources/Engine.swift apps/macos/Sources/Wirl.swift apps/macos/Sources/DragMonitor.swift apps/macos/Sources/Feedback.swift apps/macos/Tests/main.swift \
  -o "$WORK/native-tests"
cp assets/brand/filewirl-192.png "$WORK/filewirl.png" && "$WORK/native-tests"
