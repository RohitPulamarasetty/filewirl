# Filewirl media engine

`filewirl-media` is a small build of FFmpeg that Filewirl runs as a separate program. Filewirl itself is Apache-2.0; the engine and its libraries keep their own licences.

| Component | Version | Licence | Used for |
| --- | --- | --- | --- |
| [FFmpeg](https://ffmpeg.org) | 8.1.4 | LGPL 2.1 or later | Containers, decoding, filters |
| [LAME](https://lame.sourceforge.io) | 3.100 | LGPL 2 or later | MP3 encoding |
| [Opus](https://opus-codec.org) | 1.5.2 | BSD | Opus encoding |
| [libvpx](https://www.webmproject.org) | 1.15.2 | BSD, with a patent grant | VP9 encoding |

`scripts/build-media-engine.sh` in the Filewirl repository is the complete recipe. It downloads these exact versions, checks their SHA-256 values, and configures FFmpeg without GPL or nonfree parts and without network support. The FFmpeg checksum comes from a tarball whose signature verified against the FFmpeg release key `FCF986EA15E6E293A5644F10B4322F04D67658D8`.

You may replace `filewirl-media` with your own build.

## Profiles

`FILEWIRL_MEDIA_PROFILE` chooses what is compiled in. `scripts/check-media-engine.py` checks the finished program against its profile.

| | `open` (default) | `extended` |
| --- | --- | --- |
| Reads | VP8, VP9, MP3, Vorbis, Opus, FLAC, ALAC, PCM, MJPEG, PNG, GIF | also H.264, HEVC, MPEG-2, MPEG-4, ProRes, AAC, AC-3 |
| Writes | VP9, MP3, Opus, FLAC, ALAC, PCM, MJPEG, PNG, GIF | also AAC, MPEG-4 and the system's H.264 and HEVC encoders |
| Used in | every release | development only |

On Windows the open profile also contains `h264_mf`, `hevc_mf` and `aac_mf`. These hand the work to Windows' own encoders and contain no codec themselves.

The extended profile must not be distributed: its codecs may need patent licences.

## In a release

- The matching sources and the build script are attached as `media-engine-sources.tar.gz`.
- The licence texts the build writes to `licenses/` are in every installer.
- Security fixes are listed at [ffmpeg.org/security.html](https://ffmpeg.org/security.html). To update a component, change its version and checksum in the script.
