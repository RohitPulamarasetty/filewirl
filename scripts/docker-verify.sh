#!/usr/bin/env bash
# Run the tool verification scripts inside Linux containers.
#
#   scripts/docker-verify.sh build                 build the engine once (Debian 12)
#   scripts/docker-verify.sh media | ocr           build the bundled programs once
#   scripts/docker-verify.sh run ubuntu:24.04 settings-matrix
#   scripts/docker-verify.sh run fedora:42 sweep
#
# A container shares the host kernel and has no desktop: a pass here covers the
# command-line engine on that distribution's libraries, not Studio or Wirl.
# FILEWIRL_DOCKER_LIMITS="--cpus 2 --memory 2g --memory-swap 2g" stands in for an older computer.
# On Apple Silicon the containers are aarch64, not x86_64.
set -euo pipefail
cd "$(dirname "$0")/.."
VOL=filewirl-engine-target
OUT=${FILEWIRL_ENGINE_VOL:-filewirl-engine-bin}   # set to use a private volume

cmd=${1:?build | media | ocr | run IMAGE SCRIPT}
case "$cmd" in
build)
  docker volume create "$VOL" >/dev/null
  docker volume create "$OUT" >/dev/null
  docker run --rm -v "$PWD":/src:ro -v "$VOL":/target -v "$OUT":/out \
    -e CARGO_TARGET_DIR=/target -w /src rust:1-bookworm bash -ec '
      apt-get update -qq && apt-get install -y -qq nasm >/dev/null
      cargo build --release -p filewirl-cli --locked
      cp /target/release/filewirl /out/filewirl.new && mv -f /out/filewirl.new /out/filewirl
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
ocr)
  # The text recogniser the Linux packages carry (Tesseract with English).
  docker volume create "$OUT" >/dev/null
  docker volume create filewirl-media-src >/dev/null
  docker run --rm -v "$PWD":/src:ro -v "$OUT":/out -v filewirl-media-src:/work -w /src \
    rust:1-bookworm bash -ec '
      apt-get update -qq && apt-get install -y -qq cmake curl >/dev/null
      scripts/build-ocr-engine.sh /work/ocr /work/sources
      cp /work/ocr/filewirl-ocr /out/ && cp -r /work/ocr/tessdata /out/ && ls -l /out'
  ;;
run)
  image=${2:?image}
  script=${3:?settings-matrix | settings-matrix-ffmpeg | settings | tool-matrix | sweep | limits | fuzz}
  shift 3
  extra_pkgs=""
  case "$script" in
    settings-matrix) py=test-settings-matrix.py ;;
    # The rows for MP4 through an FFmpeg installed from the distribution (with x264).
    settings-matrix-ffmpeg) py=test-settings-matrix.py; extra_pkgs=ffmpeg; set -- --ffmpeg /usr/bin/ffmpeg --only "installed FFmpeg" "$@" ;;
    settings) py=test-settings.py ;;
    tool-matrix) py=test-tool-matrix.py ;;
    sweep) py=sweep-all-tools.py ;;
    limits) py=test-tool-limits.py ;;
    fuzz) py=fuzz-inputs.py ;;
    *) echo "unknown script $script" >&2; exit 2 ;;
  esac
  # Distribution-specific bootstrap: Python, venv and the libraries that check the output.
  case "$image" in
    ubuntu:*|debian:*) boot="apt-get update -qq && apt-get install -y -qq python3 python3-venv python3-pip fonts-noto-core libavif-bin libheif-examples $extra_pkgs >/dev/null && { apt-get install -y -qq libjxl-tools >/dev/null 2>&1 || echo no libjxl-tools here; }" ;;
    fedora:*) boot='dnf install -y -q python3 python3-pip google-noto-sans-fonts util-linux >/dev/null' ;;
    opensuse/*) boot='zypper -q --non-interactive install python3 python3-pip python3-virtualenv >/dev/null' ;;
    *) echo "no bootstrap for $image" >&2; exit 2 ;;
  esac
  quoted=""
  if (( $# > 0 )); then quoted=$(printf ' %q' "$@"); fi
  libs='pillow==12.0.0 pypdf==6.16.1 openpyxl==3.1.5 av==16.0.1 py7zr==1.1.4 psutil==7.2.2 cryptography python-docx==1.2.0 python-pptx==1.0.2 pillow-jxl-plugin pillow-heif numpy'
  # shellcheck disable=SC2086 # the limits are several words
  docker run --rm ${FILEWIRL_DOCKER_LIMITS:-} -v "$PWD":/src:ro -v "$OUT":/engine:ro \
    -e FILEWIRL_MEDIA_PROFILE=open -e PYTHONDONTWRITEBYTECODE=1 "$image" bash -ec "
      $boot
      python3 -m venv /tmp/v && /tmp/v/bin/pip install -q $libs
      cat /etc/os-release | head -2
      # Root writes into locked folders, so the checks run as an ordinary user.
      mkdir -p /tmp/home && chown 1000:1000 /tmp/home && export HOME=/tmp/home
      # Laid out as in a package: programs in bin, the recogniser's data in lib.
      app=/tmp/app && mkdir -p \$app/bin '/tmp/app/lib/Filewirl Studio' && cp /engine/filewirl* \$app/bin/
      [ ! -d /engine/tessdata ] || cp -r /engine/tessdata '/tmp/app/lib/Filewirl Studio/'
      cd /src && setpriv --reuid 1000 --regid 1000 --clear-groups /tmp/v/bin/python scripts/$py --engine /tmp/app/bin/filewirl$quoted"
  ;;
*) echo "unknown command $cmd" >&2; exit 2 ;;
esac
