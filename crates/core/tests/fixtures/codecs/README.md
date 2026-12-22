# Phone-style test videos

Unless the table says otherwise: two seconds, 160 × 96, 25 frames a second, with a
440 Hz stereo tone (AAC, 44.1 kHz).
The picture is a moving white square on a red left half and a blue right half, so
tests can tell a correct frame, a wrong colour and a wrong orientation apart.

| File | Picture | Notes |
| --- | --- | --- |
| `h264-aac.mp4` | H.264 | |
| `hevc-aac.mp4` | HEVC (`hvc1`) | |
| `h264-aac-portrait.mp4` | H.264 | Stored 160 × 96 with a display matrix of 90 degrees, so it plays as 96 × 160 |
| `h264-1080.mp4` | H.264, 1920 × 1080 | BT.709, 1 second, silent |
| `hevc-1080.mp4` | HEVC, 1920 × 1080 | BT.709, 1 second, silent |
| `hevc-hdr.mp4` | HEVC Main 10, 640 × 360 | 10-bit HLG, BT.2020, 1 second, silent |

They contain no third-party material. `scripts/make-codec-fixtures.sh` makes the
first three from synthetic pictures and a generated tone, and
`scripts/make-hd-fixtures.swift` the others, both with Apple's VideoToolbox encoders.
The public Filewirl media engine can't write these codecs, so they are committed
rather than generated during tests. The bytes are test data, not an encoder or
decoder.
