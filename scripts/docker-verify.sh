#!/usr/bin/env bash
# Run the tool verification scripts inside Linux containers.
#
#   scripts/docker-verify.sh build                 build the engine once (Debian 12)
#   scripts/docker-verify.sh run ubuntu:24.04 settings-matrix
#   scripts/docker-verify.sh run fedora:42 sweep
#
# A container shares the host kernel and has no desktop: a pass here covers the
# command-line engine on that distribution's libraries, not Studio or Wirl.
# On Apple Silicon the containers are aarch64, not x86_64.
set -euo pipefail
cd "$(dirname "$0")/.."
VOL=filewirl-engine-target
OUT=filewirl-engine-bin

cmd=${1:?build | media | run IMAGE SCRIPT}
case "$cmd" in
build)
  docker volume create "$VOL" >/dev/null
  docker volume create "$OUT" >/dev/null
  docker run --rm -v "$PWD":/src:ro -v "$VOL":/target -v "$OUT":/out \
    -e CARGO_TARGET_DIR=/target -w /src rust:1-bookworm bash -ec '
      apt-get update -qq && apt-get install -y -qq nasm >/dev/null
      cargo build --release -p filewirl-cli --locked
      cp /target/release/filewirl /out/filewirl
      ls -l /out'
  ;;
media)
  # The open-formats media engine (FFmpeg, LGPL). Takes a while on a first build.
  docker volume create "$OUT" >/dev/null
  docker volume create filewirl-media-src >/dev/null
  docker run --rm -v "$PWD":/src:ro -v "$OUT":/out -v filewirl-media-src:/work -w /src \
    -e FILEWIRL_MEDIA_PROFILE=open rust:1-bookworm bash -ec '
      apt-get update -qq && apt-get install -y -qq nasm pkg-config zlib1g-dev make xz-utils curl python3 >/dev/null
      scripts/build-media-engine.sh /work/engine /work/sources
      cp /work/engine/filewirl-media /out/ && ls -l /out'
  ;;
run)
  image=${2:?image}
  script=${3:?settings-matrix | settings | tool-matrix | sweep | limits | fuzz}
  shift 3
  case "$script" in
    settings-matrix) py=test-settings-matrix.py ;;
    settings) py=test-settings.py ;;
    tool-matrix) py=test-tool-matrix.py ;;
    sweep) py=sweep-all-tools.py ;;
    limits) py=test-tool-limits.py ;;
    fuzz) py=fuzz-inputs.py ;;
    *) echo "unknown script $script" >&2; exit 2 ;;
  esac
  # Distribution-specific bootstrap: Python, venv and the libraries that check the output.
  case "$image" in
    ubuntu:*|debian:*) boot='apt-get update -qq && apt-get install -y -qq python3 python3-venv python3-pip fonts-noto-core >/dev/null' ;;
    fedora:*) boot='dnf install -y -q python3 python3-pip google-noto-sans-fonts >/dev/null' ;;
    opensuse/*) boot='zypper -q --non-interactive install python3 python3-pip python3-virtualenv >/dev/null' ;;
    *) echo "no bootstrap for $image" >&2; exit 2 ;;
  esac
  libs='pillow==12.0.0 pypdf==6.16.1 openpyxl==3.1.5 av==16.0.1 py7zr==1.1.4 psutil==7.2.2 cryptography python-docx==1.2.0 python-pptx==1.0.2'
  docker run --rm -v "$PWD":/src:ro -v "$OUT":/engine:ro \
    -e FILEWIRL_MEDIA_PROFILE=open -e PYTHONDONTWRITEBYTECODE=1 "$image" bash -ec "
      $boot
      python3 -m venv /tmp/v && /tmp/v/bin/pip install -q $libs
      cat /etc/os-release | head -2
      cd /src && /tmp/v/bin/python scripts/$py --engine /engine/filewirl $*"
  ;;
*) echo "unknown command $cmd" >&2; exit 2 ;;
esac
