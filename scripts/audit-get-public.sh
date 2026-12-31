#!/bin/bash
# Installs the public release as a person would, after checking it against the published list.
# Names the installed programs in APP and ENGINE for the next steps.
set -euo pipefail
V=${V:-1.3.0}; B=https://github.com/RohitPulamarasetty/filewirl/releases/download/v$V
case "$RUNNER_OS" in
  Linux) f=Filewirl.Studio_${V}_amd64.deb;; Windows) f=Filewirl.Studio_${V}_x64-setup.exe;; macOS) f=Filewirl-$V-macos-universal.dmg;; esac
mkdir -p public; cd public
if curl -fsSL --retry 3 -O "$B/$f" 2>/dev/null; then curl -fsSL --retry 5 -O "$B/SHA256SUMS.txt"; echo "SOURCE: public download, no sign-in"
elif [ "$RUNNER_OS" = Windows ]; then gh release download candidate-bb5959a -p "$f" -p "SHA256SUMS*"; sed "s/Filewirl Studio/Filewirl.Studio/" SHA256SUMS-*.txt > SHA256SUMS.txt; echo "SOURCE: the candidate"
else gh release download "v$V" -p "$f" -p "SHA256SUMS*"; mv SHA256SUMS-*.txt SHA256SUMS.txt; echo "SOURCE: the draft"; fi
want=$(grep -F "$f" SHA256SUMS.txt | cut -d' ' -f1)
if command -v sha256sum >/dev/null; then got=$(sha256sum "$f" | cut -d' ' -f1); else got=$(shasum -a 256 "$f" | cut -d' ' -f1); fi
[ -n "$want" ] && [ "$want" = "$got" ] || { echo "checksum differs"; exit 1; }; echo "file $f $got"
case "$RUNNER_OS" in
  Linux) sudo apt-get install -y "./$f" >/dev/null; APP=/usr/bin/filewirl-studio; ENGINE=/usr/bin/filewirl-engine;;
  Windows) powershell -NoProfile -Command "Start-Process -FilePath './$f' -ArgumentList '/S' -Wait"; sleep 5
    d="$(cygpath -m "$LOCALAPPDATA")/Filewirl Studio"; powershell -NoProfile -Command "Get-Process filewirl-studio -ErrorAction SilentlyContinue | Stop-Process -Force; exit 0"
    APP="$d/filewirl-studio.exe"; ENGINE="$d/filewirl-engine.exe";;
  macOS) at=$(hdiutil attach -nobrowse -readonly "$f" | grep -o '/Volumes/.*'); ditto "$at/Filewirl.app" /Applications/Filewirl.app; hdiutil detach "$at" >/dev/null
    APP="/Applications/Filewirl.app/Contents/Resources/Filewirl Studio.app"; ENGINE=/Applications/Filewirl.app/Contents/MacOS/filewirl-engine;;
esac
test -e "$APP"; "$ENGINE" --version
echo "APP=$APP" >> "$GITHUB_ENV"; echo "ENGINE=$ENGINE" >> "$GITHUB_ENV"
