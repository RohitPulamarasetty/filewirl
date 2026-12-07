# Filewirl media engine

`filewirl-media` is a minimal build of FFmpeg that Filewirl runs as a separate
program for formats its own Rust code does not write. Filewirl itself stays
Apache-2.0; the engine and its libraries keep their own licences.

| Component | Version | Licence | Used for |
| --- | --- | --- | --- |
| FFmpeg | 8.1.4 | LGPL 2.1 or later | Containers, decoding, filters |
| LAME | 3.100 | LGPL 2 or later | MP3 encoding |
| Opus | 1.5.2 | BSD | Opus encoding |
| libvpx | 1.15.2 | BSD, with patent grant | VP9 encoding |

`scripts/build-media-engine.sh` is the complete build recipe: it downloads those
exact releases, checks their SHA-256 values and configures FFmpeg without GPL or
nonfree parts and without network support. The pinned FFmpeg checksum was taken
from a tarball whose signature verified against the FFmpeg release key
`FCF986EA15E6E293A5644F10B4322F04D67658D8`.

## Two build profiles

`FILEWIRL_MEDIA_PROFILE` selects what is compiled in. Both are LGPL builds, and
`scripts/check-media-engine.py` checks the finished program against its profile.

| | `open` (default) | `extended` |
| --- | --- | --- |
| Reads | VP8, VP9, MP3, Vorbis, Opus, FLAC, ALAC, PCM, MJPEG, PNG, GIF | adds H.264, HEVC, MPEG-2, MPEG-4, ProRes, AAC, AC-3 |
| Writes | VP9, MP3, Opus, FLAC, ALAC, PCM, MJPEG, PNG, GIF | adds AAC, MPEG-4 and the system H.264/HEVC encoders |
| Use | the only profile a release build accepts | internal development and testing |

These are build configurations of one application, not editions. An open build
cannot read the usual H.264 MP4; on macOS, Apple's own converter still covers
MP4, MOV and M4V.

## Before publishing binaries

- Publish the corresponding source tarballs and this script beside every
  release that contains the engine (LGPL). CI uploads them as a separate artifact.
- Ship the licence texts the build writes to `licenses/`.
- Users must be able to replace the engine with their own build.
- **Patents are separate from copyright licences.** AAC, H.264 and HEVC may be
  covered by patents in some countries. Operating-system encoders (VideoToolbox,
  Media Foundation) are used for H.264 where available. Whether the built-in AAC
  encoder and the H.264 and HEVC decoders may be distributed is an owner and
  legal decision that has not been made.
- The open profile avoids those codecs. That is not legal clearance: MP3, VP9
  and the other formats, and the countries of distribution, still deserve review.

## Keeping it current

Check <https://ffmpeg.org/security.html> and the library release pages before
each release, then update the version and checksum in the script.
