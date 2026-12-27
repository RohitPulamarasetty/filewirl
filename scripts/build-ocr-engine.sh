#!/bin/bash
# Build Filewirl's text recogniser for Linux: Tesseract (filewirl-ocr) with its
# small English model, from pinned official sources. macOS and Windows use the
# recogniser that comes with the system.
# Usage: scripts/build-ocr-engine.sh OUTPUT_DIRECTORY [SOURCE_CACHE]
# See assets/licenses/OCR-ENGINE.md.
set -euo pipefail
[[ $# -ge 1 ]] || { echo "Usage: $0 OUTPUT_DIRECTORY [SOURCE_CACHE]" >&2; exit 2; }
[[ "$(uname -s)" == Linux ]] || { echo 'The bundled recogniser is for Linux' >&2; exit 2; }
mkdir -p "$1" "${2:-$1/sources}"
OUT=$(cd "$1" && pwd)
CACHE=$(cd "${2:-$1/sources}" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
PREFIX="$WORK/prefix"
JOBS=$(nproc)

fetch() { # file sha256 url
  # A name server that is briefly away is worth about a minute's wait; a part file is never kept.
  [[ -f "$CACHE/$1" ]] || { curl -sSfL --retry 6 --retry-all-errors -o "$CACHE/$1.part" "$3" && mv "$CACHE/$1.part" "$CACHE/$1"; }
  echo "$2  $CACHE/$1" | sha256sum -c -
}
fetch leptonica-1.87.0.tar.gz c73363397f96eb1295602bf44d708a994ad42046c791bf03ea0505d829bdb6a7 \
  https://github.com/DanBloomberg/leptonica/releases/download/1.87.0/leptonica-1.87.0.tar.gz
fetch tesseract-5.5.6.tar.gz 0344a7f4dee60cb59aa3898537db71e704657e7ed5d1ab3d4abf21f15c8a6cdd \
  https://github.com/tesseract-ocr/tesseract/archive/refs/tags/5.5.6.tar.gz
fetch eng.traineddata 7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2 \
  https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/87416418657359cb625c412a48b6e1d6d41c29bd/eng.traineddata
tar -xf "$CACHE/leptonica-1.87.0.tar.gz" -C "$WORK"
tar -xf "$CACHE/tesseract-5.5.6.tar.gz" -C "$WORK"

# Filewirl hands over an uncompressed bitmap, so no picture library is needed.
COMMON=(-DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF "-DCMAKE_INSTALL_PREFIX=$PREFIX" "-DCMAKE_PREFIX_PATH=$PREFIX")
cmake -S "$WORK/leptonica-1.87.0" -B "$WORK/lept" "${COMMON[@]}" \
  -DENABLE_{ZLIB,PNG,GIF,JPEG,TIFF,WEBP,OPENJPEG}=OFF > "$OUT/configure.log"
cmake --build "$WORK/lept" -j"$JOBS" --target install >> "$OUT/configure.log"
# No network, archive or training parts. The processor's faster instructions
# are chosen while running, so the program also works on older computers.
cmake -S "$WORK/tesseract-5.5.6" -B "$WORK/tess" "${COMMON[@]}" \
  -DBUILD_TRAINING_TOOLS=OFF -DGRAPHICS_DISABLED=ON -DDISABLED_LEGACY_ENGINE=ON \
  -DDISABLE_TIFF=ON -DDISABLE_ARCHIVE=ON -DDISABLE_CURL=ON -DOPENMP_BUILD=OFF \
  -DENABLE_NATIVE=OFF -DENABLE_CCACHE=OFF -DINSTALL_CONFIGS=OFF \
  "-DCMAKE_EXE_LINKER_FLAGS=-static-libstdc++ -static-libgcc" >> "$OUT/configure.log"
cmake --build "$WORK/tess" -j"$JOBS" --target tesseract >> "$OUT/configure.log"

program=$(find "$WORK/tess" -type f -name tesseract -perm -u+x | head -1)
strip -o "$OUT/filewirl-ocr" "$program"
mkdir -p "$OUT/tessdata" "$OUT/licenses"
cp "$CACHE/eng.traineddata" "$OUT/tessdata/"
cp "$WORK/tesseract-5.5.6/LICENSE" "$OUT/licenses/Tesseract-Apache-2.0.txt"
cp "$WORK/leptonica-1.87.0/leptonica-license.txt" "$OUT/licenses/Leptonica-BSD.txt"

# It must run on its own: only the C library may come from the system.
if ldd "$OUT/filewirl-ocr" | grep -Ev 'linux-vdso|ld-linux|lib(c|m|pthread|dl|rt)\.so'; then
  echo 'filewirl-ocr needs a library Linux may not have' >&2; exit 1
fi
"$OUT/filewirl-ocr" --tessdata-dir "$OUT/tessdata" --list-langs | grep -qx eng
ls -l "$OUT/filewirl-ocr" "$OUT/tessdata"
