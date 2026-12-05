#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
WORK=$(mktemp -d "${TMPDIR:-/tmp}/filewirl-native-tests.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -swift-version 6 -warnings-as-errors -target "$(uname -m)-apple-macos13.0" \
  apps/macos/Sources/Engine.swift apps/macos/Sources/Wirl.swift apps/macos/Sources/DragMonitor.swift apps/macos/Sources/Feedback.swift apps/macos/Tests/main.swift \
  -o "$WORK/native-tests"
"$WORK/native-tests"
