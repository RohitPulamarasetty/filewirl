# Phone-style test videos

Two seconds, 160 × 96, 25 frames a second, with a 440 Hz stereo tone (AAC, 44.1 kHz).
The picture is a moving white square on a red left half and a blue right half, so
tests can tell a correct frame, a wrong colour and a wrong orientation apart.

| File | Picture | Notes |
| --- | --- | --- |
| `h264-aac.mp4` | H.264 | |
| `hevc-aac.mp4` | HEVC (`hvc1`) | |
| `h264-aac-portrait.mp4` | H.264 | Stored 160 × 96 with a display matrix of 90 degrees, so it plays as 96 × 160 |

They contain no third-party material. `scripts/make-codec-fixtures.sh` makes them
from synthetic pictures and a generated tone using Apple's VideoToolbox encoders;
the public Filewirl media engine can't write these codecs, so they are committed
rather than generated during tests. The bytes are test data, not an encoder or
decoder.
