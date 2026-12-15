# Stereo Vorbis test files

Two seconds, 44.1 kHz stereo: a 440 Hz sine on the left channel and a 660 Hz sine
on the right, so a test can tell a swapped, doubled or distorted channel apart.

| File | Notes |
| --- | --- |
| `vorbis-stereo.ogg` | Ogg Vorbis written by libvorbis through FFmpeg (`-c:a libvorbis -q:a 3`, Debian 12 `ffmpeg` in a container) |
| `vorbis-stereo.mkv` | The same Vorbis packets copied (`-c copy`) into Matroska |

Decoded by the reference decoder (`oggdec`, libvorbis), both channels hold their
own tone with 88,200 frames. Filewirl's decoder matches that reference to
77 dB on both channels (Ogg) and 74 dB (Matroska, which also reads 440 extra
frames at the end: Matroska gives Vorbis no end trim that Filewirl's reader uses).
They contain no third-party material: generated sine waves only.
