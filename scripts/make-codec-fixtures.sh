#!/bin/bash
# Regenerates the phone-style test videos in crates/core/tests/fixtures/codecs.
# They are made only from synthetic pictures (a moving square on two colour
# fields) and a sine tone, so no third-party content is involved. The encoders
# are Apple's VideoToolbox H.264 and HEVC and FFmpeg's AAC, reached through an
# internal "extended" media engine build on a Mac; the public engine cannot
# write them. Usage: scripts/make-codec-fixtures.sh EXTENDED_ENGINE OUTPUT_DIR
set -euo pipefail
[[ $# -eq 2 ]] || { echo "Usage: $0 EXTENDED_ENGINE OUTPUT_DIR" >&2; exit 2; }
ENGINE=$1; OUT=$2
mkdir -p "$OUT"
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
python3 - "$WORK" <<'PY'
import math, os, struct, sys, wave, zlib
work = sys.argv[1]
W, H = 160, 96
def write_png(path, fn):
    rows = bytearray()
    for y in range(H):
        rows.append(0)
        for x in range(W):
            rows.extend(fn(x, y))
    def chunk(tag, data):
        body = struct.pack('>I', len(data)) + tag + data
        return body + struct.pack('>I', zlib.crc32(tag + data) & 0xffffffff)
    with open(path, 'wb') as f:
        f.write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', W, H, 8, 2, 0, 0, 0))
                + chunk(b'IDAT', zlib.compress(bytes(rows), 6)) + chunk(b'IEND', b''))
for n in range(50):
    def px(x, y, n=n):
        if abs(x - (10 + n * 2.8)) < 8 and abs(y - H // 2) < 8:
            return (255, 255, 255)
        return (200, 40, 40) if x < W // 2 else (40, 40, 200)
    write_png(os.path.join(work, f'p{n:02d}.png'), px)
with wave.open(os.path.join(work, 'tone.wav'), 'wb') as w:
    w.setnchannels(2); w.setsampwidth(2); w.setframerate(44100)
    w.writeframes(b''.join(struct.pack('<hh', v, v) for v in
                  (int(8000 * math.sin(2 * math.pi * 440 * i / 44100)) for i in range(88200))))
PY
common=(-v error -y -framerate 25 -i "$WORK/p%02d.png" -i "$WORK/tone.wav" -map 0:v -map 1:a)
"$ENGINE" "${common[@]}" -c:v h264_videotoolbox -allow_sw 1 -b:v 300k -pix_fmt yuv420p -c:a aac -b:a 64k -shortest -movflags +faststart "$OUT/h264-aac.mp4"
"$ENGINE" "${common[@]}" -c:v hevc_videotoolbox -allow_sw 1 -tag:v hvc1 -b:v 300k -pix_fmt yuv420p -c:a aac -b:a 64k -shortest -movflags +faststart "$OUT/hevc-aac.mp4"
# The same video stored sideways with a turn to apply, as phones record it.
"$ENGINE" -v error -y -display_rotation 90 -i "$OUT/h264-aac.mp4" -c copy "$OUT/h264-aac-portrait.mp4"
