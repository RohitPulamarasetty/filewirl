#!/bin/bash
# Build Filewirl's media engine: a minimal LGPL FFmpeg program (filewirl-media)
# from pinned official sources. No GPL or nonfree parts and no network support.
# Usage: scripts/build-media-engine.sh OUTPUT_DIRECTORY [SOURCE_CACHE]
# FILEWIRL_MEDIA_PROFILE picks the codecs: "open" (default) has no H.264, HEVC,
# AAC, MPEG-2/4, AC-3 or ProRes of its own (on Windows it reaches Windows' own
# H.264 and AAC encoders); "extended" adds them, for internal builds only.
# FILEWIRL_MEDIA_ARCH=x86_64|arm64 builds for the other Mac architecture.
# Runs on macOS, Linux and Windows (MSYS2 MinGW). See assets/licenses/MEDIA-ENGINE.md.
set -euo pipefail
[[ $# -ge 1 ]] || { echo "Usage: $0 OUTPUT_DIRECTORY [SOURCE_CACHE]" >&2; exit 2; }
mkdir -p "$1" "${2:-$1/sources}"
OUT=$(cd "$1" && pwd)
SCRIPTS=$(cd "$(dirname "$0")" && pwd)
CACHE=$(cd "${2:-$1/sources}" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
PREFIX="$WORK/prefix"
PROFILE=${FILEWIRL_MEDIA_PROFILE:-open}
[[ "$PROFILE" == open || "$PROFILE" == extended ]] || { echo 'FILEWIRL_MEDIA_PROFILE is open or extended' >&2; exit 2; }
HOST=(); VPX_TARGET=(); CROSS=()
if [[ -n "${FILEWIRL_MEDIA_ARCH:-}" ]]; then
  [[ "$(uname -s)" == Darwin ]] || { echo 'FILEWIRL_MEDIA_ARCH is for macOS' >&2; exit 2; }
  case "$FILEWIRL_MEDIA_ARCH" in
    x86_64) HOST=(--host=x86_64-apple-darwin); VPX_TARGET=(--target=x86_64-darwin20-gcc) ;;
    arm64) HOST=(--host=aarch64-apple-darwin); VPX_TARGET=(--target=arm64-darwin20-gcc) ;;
    *) echo 'FILEWIRL_MEDIA_ARCH is x86_64 or arm64' >&2; exit 2 ;;
  esac
  export CC="clang -arch $FILEWIRL_MEDIA_ARCH" CXX="clang++ -arch $FILEWIRL_MEDIA_ARCH"
  CROSS=(--enable-cross-compile "--arch=$FILEWIRL_MEDIA_ARCH" --target-os=darwin "--cc=$CC")
fi
# The bundled libraries and the program must share one minimum macOS version.
[[ "$(uname -s)" == Darwin ]] && export MACOSX_DEPLOYMENT_TARGET=11.0
JOBS=$( (nproc || sysctl -n hw.ncpu) 2>/dev/null | head -1)

fetch() { # file sha256 url
  # A name server that is briefly away is worth about a minute's wait; a part file is never kept.
  [[ -f "$CACHE/$1" ]] || { curl -sSfL --retry 6 --retry-all-errors -o "$CACHE/$1.part" "$3" && mv "$CACHE/$1.part" "$CACHE/$1"; }
  echo "$2  $CACHE/$1" | { command -v sha256sum >/dev/null && sha256sum -c - || shasum -a 256 -c -; }
  tar -xf "$CACHE/$1" -C "$WORK"
}
fetch ffmpeg-8.1.4.tar.xz 8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac \
  https://ffmpeg.org/releases/ffmpeg-8.1.4.tar.xz
fetch lame-3.100.tar.gz ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e \
  https://downloads.sourceforge.net/project/lame/lame/3.100/lame-3.100.tar.gz
fetch opus-1.5.2.tar.gz 65c1d2f78b9f2fb20082c38cbe47c951ad5839345876e46941612ee87f9a7ce1 \
  https://downloads.xiph.org/releases/opus/opus-1.5.2.tar.gz
fetch libvpx-1.15.2.tar.gz 26fcd3db88045dee380e581862a6ef106f49b74b6396ee95c2993a260b4636aa \
  https://github.com/webmproject/libvpx/archive/refs/tags/v1.15.2.tar.gz

(cd "$WORK/lame-3.100" && ./configure --prefix="$PREFIX" ${HOST[@]+"${HOST[@]}"} --disable-shared --enable-static \
  --disable-frontend --disable-decoder >/dev/null && make -j"$JOBS" >/dev/null && make install >/dev/null)
(cd "$WORK/opus-1.5.2" && ./configure --prefix="$PREFIX" ${HOST[@]+"${HOST[@]}"} --disable-shared --enable-static \
  --disable-doc --disable-extra-programs >/dev/null && make -j"$JOBS" >/dev/null && make install >/dev/null)
(cd "$WORK/libvpx-1.15.2" && ./configure --prefix="$PREFIX" ${VPX_TARGET[@]+"${VPX_TARGET[@]}"} --disable-shared --enable-static \
  --disable-examples --disable-tools --disable-docs --disable-unit-tests --enable-vp9-highbitdepth \
  >/dev/null && make -j"$JOBS" >/dev/null && make install >/dev/null)

# Royalty-free or long-expired formats. rawvideo and s16le are uncompressed
# containers: the Windows Media Foundation bridge pipes decoded frames and sound in.
DECODERS=rawvideo,vp8,vp9,mjpeg,png,gif,mp3,flac,vorbis,opus,alac,pcm_s16le,pcm_s24le,pcm_s32le,pcm_f32le,pcm_s16be,pcm_s24be,pcm_u8,subrip,webvtt,ass
ENCODERS=wrapped_avframe,libmp3lame,libopus,libvpx_vp9,alac,flac,mjpeg,png,gif,pcm_s16le,pcm_s24le,pcm_s16be,pcm_s24be,subrip,webvtt
PARSERS=vp8,vp9,mpegaudio,flac,opus,vorbis,gif
# AVI keeps a film's decoding header in its first picture. Copied to MOV for the
# system's decoder, the film needs it in the index; extract_extradata puts it there.
BSFS=vp9_superframe,extract_extradata
PLATFORM=()
# Windows: FFmpeg's thin wrappers around Windows' own Media Foundation H.264 and
# AAC encoders, in both profiles. They contain no codec of their own: the
# encoder is the one Windows provides, and without it they report an error.
# FFmpeg's wrapper source needs its Direct3D 11 header support to compile.
# macOS and Linux get no equivalent here; see docs/media-formats.md.
case "$(uname -s)" in
  # Windows' encoders leave the colour label out; the metadata filters add it.
  MINGW*|MSYS*) BSFS+=,h264_metadata,hevc_metadata; PLATFORM+=(--enable-mediafoundation --enable-d3d11va --enable-encoder=h264_mf,hevc_mf,aac_mf) ;;
esac
if [[ "$PROFILE" == extended ]]; then
  DECODERS+=,h264,hevc,mpeg4,mpeg2video,prores,aac,ac3,mov_text
  ENCODERS+=,aac,mpeg4,mov_text
  PARSERS+=,h264,hevc,mpeg4video,mpegvideo,aac,ac3
  BSFS+=,aac_adtstoasc,h264_mp4toannexb,hevc_mp4toannexb
  case "$(uname -s)" in
    Darwin) PLATFORM=(--enable-videotoolbox --enable-encoder=h264_videotoolbox,hevc_videotoolbox) ;;
  esac
fi
[[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] && PLATFORM+=(--extra-ldflags=-static)

cd "$WORK/ffmpeg-8.1.4"
CONFIGURE=(
  --disable-everything --disable-autodetect --disable-network --disable-doc --disable-debug
  --disable-ffplay --disable-ffprobe --disable-shared --enable-static --enable-zlib
  --enable-libmp3lame --enable-libopus --enable-libvpx
  --enable-protocol=file,pipe
  --enable-demuxer=rawvideo,pcm_s16le,mov,matroska,avi,mp3,aac,wav,flac,ogg,aiff,caf,gif,image2,srt,webvtt,ass
  --enable-muxer=null,mp4,mov,ipod,matroska,webm,mp3,adts,ogg,opus,wav,flac,aiff,caf,gif,image2,srt,webvtt
  "--enable-decoder=$DECODERS"
  "--enable-encoder=$ENCODERS"
  "--enable-parser=$PARSERS"
  "--enable-bsf=$BSFS"
  --enable-filter=scale,colorchannelmixer,crop,pad,transpose,hflip,vflip,fps,format,setsar,setpts,trim,overlay,concat,split,palettegen,paletteuse,null,anull,aresample,aformat,atempo,volume,afade,loudnorm,silenceremove,atrim,asetpts,amix
  "--extra-cflags=-I$PREFIX/include" "--extra-ldflags=-L$PREFIX/lib" --extra-libs=-lm
  --pkg-config-flags=--static
)
export PKG_CONFIG_PATH="$PREFIX/lib/pkgconfig"
./configure "${CONFIGURE[@]}" ${CROSS[@]+"${CROSS[@]}"} ${PLATFORM[@]+"${PLATFORM[@]}"} > "$OUT/configure.log"
grep -q '^License: LGPL' "$OUT/configure.log" || { echo 'Build is not LGPL' >&2; exit 1; }
make -j"$JOBS" >/dev/null

EXT=""; [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] && EXT=.exe
cp "ffmpeg$EXT" "$OUT/filewirl-media$EXT"
strip "$OUT/filewirl-media$EXT"
mkdir -p "$OUT/licenses"
cp COPYING.LGPLv2.1 "$OUT/licenses/FFmpeg-LGPL-2.1.txt"
cp LICENSE.md "$OUT/licenses/FFmpeg-LICENSE.md"
cp "$WORK/lame-3.100/COPYING" "$OUT/licenses/LAME-LGPL-2.txt"
cp "$WORK/opus-1.5.2/COPYING" "$OUT/licenses/Opus-BSD.txt"
cp "$WORK/libvpx-1.15.2/LICENSE" "$OUT/licenses/libvpx-BSD.txt"
cp "$WORK/libvpx-1.15.2/PATENTS" "$OUT/licenses/libvpx-PATENTS.txt"
# Windows links the MinGW runtime and zlib into the program, so their notices
# travel with it. MSYS2 installs each package's texts under share/licenses.
if [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]]; then
  for package in crt winpthreads libwinpthread gcc-libs zlib; do
    texts="${MINGW_PREFIX:?}/share/licenses/$package"
    if [[ -d "$texts" ]]; then
      for text in "$texts"/*; do cp "$text" "$OUT/licenses/$package-$(basename "$text")"; done
    fi
  done
  compgen -G "$OUT/licenses/crt-*" >/dev/null || { echo 'MinGW runtime licence texts are missing' >&2; exit 1; }
fi
printf '%s\n' "${CONFIGURE[@]/$PREFIX/PREFIX}" ${PLATFORM[@]+"${PLATFORM[@]}"} > "$OUT/licenses/FFmpeg-configuration.txt"
echo "$PROFILE" > "$OUT/licenses/PROFILE.txt"
# A cross-built program may not run here; the caller checks it where it can.
if [[ -z "${FILEWIRL_MEDIA_ARCH:-}" ]]; then
  python3 "$SCRIPTS/check-media-engine.py" "$OUT/filewirl-media$EXT" "$PROFILE"
fi
(cd "$OUT" && { command -v sha256sum >/dev/null && sha256sum "filewirl-media$EXT" || shasum -a 256 "filewirl-media$EXT"; } > SHA256SUMS.txt)
ls -l "$OUT/filewirl-media$EXT"
