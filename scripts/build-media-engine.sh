#!/bin/bash
# Build Filewirl's media engine: a minimal LGPL FFmpeg program (filewirl-media)
# from pinned official sources. No GPL or nonfree parts and no network support.
# Usage: scripts/build-media-engine.sh OUTPUT_DIRECTORY [SOURCE_CACHE]
# Runs on macOS, Linux and Windows (MSYS2 MinGW). See assets/licenses/MEDIA-ENGINE.md.
set -euo pipefail
[[ $# -ge 1 ]] || { echo "Usage: $0 OUTPUT_DIRECTORY [SOURCE_CACHE]" >&2; exit 2; }
mkdir -p "$1" "${2:-$1/sources}"
OUT=$(cd "$1" && pwd)
CACHE=$(cd "${2:-$1/sources}" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
PREFIX="$WORK/prefix"
# The bundled libraries and the program must share one minimum macOS version.
[[ "$(uname -s)" == Darwin ]] && export MACOSX_DEPLOYMENT_TARGET=11.0
JOBS=$( (nproc || sysctl -n hw.ncpu) 2>/dev/null | head -1)

fetch() { # file sha256 url
  [[ -f "$CACHE/$1" ]] || curl -sSfL --retry 3 -o "$CACHE/$1" "$3"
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

(cd "$WORK/lame-3.100" && ./configure --prefix="$PREFIX" --disable-shared --enable-static \
  --disable-frontend --disable-decoder >/dev/null && make -j"$JOBS" >/dev/null && make install >/dev/null)
(cd "$WORK/opus-1.5.2" && ./configure --prefix="$PREFIX" --disable-shared --enable-static \
  --disable-doc --disable-extra-programs >/dev/null && make -j"$JOBS" >/dev/null && make install >/dev/null)
(cd "$WORK/libvpx-1.15.2" && ./configure --prefix="$PREFIX" --disable-shared --enable-static \
  --disable-examples --disable-tools --disable-docs --disable-unit-tests --enable-vp9-highbitdepth \
  >/dev/null && make -j"$JOBS" >/dev/null && make install >/dev/null)

PLATFORM=()
case "$(uname -s)" in
  Darwin) PLATFORM=(--enable-videotoolbox --enable-encoder=h264_videotoolbox,hevc_videotoolbox) ;;
  MINGW*|MSYS*) PLATFORM=(--enable-mediafoundation --enable-d3d11va --enable-encoder=h264_mf --extra-ldflags=-static) ;;
esac

cd "$WORK/ffmpeg-8.1.4"
CONFIGURE=(
  --disable-everything --disable-autodetect --disable-network --disable-doc --disable-debug
  --disable-ffplay --disable-ffprobe --disable-shared --enable-static --enable-zlib
  --enable-libmp3lame --enable-libopus --enable-libvpx
  --enable-protocol=file,pipe
  --enable-demuxer=mov,matroska,avi,mp3,aac,wav,flac,ogg,aiff,caf,gif,image2,srt,webvtt,ass
  --enable-muxer=null,mp4,mov,ipod,matroska,webm,mp3,adts,ogg,opus,wav,flac,aiff,caf,gif,image2,srt,webvtt
  --enable-decoder=h264,hevc,vp8,vp9,mpeg4,mpeg2video,mjpeg,prores,png,gif,aac,mp3,flac,vorbis,opus,alac,ac3,pcm_s16le,pcm_s24le,pcm_s32le,pcm_f32le,pcm_s16be,pcm_s24be,pcm_u8,mov_text,subrip,webvtt,ass
  --enable-encoder=wrapped_avframe,libmp3lame,libopus,libvpx_vp9,aac,alac,flac,mpeg4,mjpeg,png,gif,pcm_s16le,pcm_s24le,pcm_s16be,pcm_s24be,mov_text,subrip,webvtt
  --enable-parser=h264,hevc,vp8,vp9,mpeg4video,mpegvideo,aac,mpegaudio,flac,opus,vorbis,ac3
  --enable-bsf=aac_adtstoasc,h264_mp4toannexb,hevc_mp4toannexb,vp9_superframe
  --enable-filter=scale,crop,pad,transpose,hflip,vflip,fps,format,setsar,setpts,trim,overlay,concat,split,palettegen,paletteuse,null,anull,aresample,aformat,atempo,volume,afade,loudnorm,silenceremove,atrim,asetpts,amix
  "--extra-cflags=-I$PREFIX/include" "--extra-ldflags=-L$PREFIX/lib" --extra-libs=-lm
  --pkg-config-flags=--static
)
export PKG_CONFIG_PATH="$PREFIX/lib/pkgconfig"
./configure "${CONFIGURE[@]}" ${PLATFORM[@]+"${PLATFORM[@]}"} > "$OUT/configure.log"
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
printf '%s\n' "${CONFIGURE[@]/$PREFIX/PREFIX}" ${PLATFORM[@]+"${PLATFORM[@]}"} > "$OUT/licenses/FFmpeg-configuration.txt"
(cd "$OUT" && { command -v sha256sum >/dev/null && sha256sum "filewirl-media$EXT" || shasum -a 256 "filewirl-media$EXT"; } > SHA256SUMS.txt)
ls -l "$OUT/filewirl-media$EXT"
