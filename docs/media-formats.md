# Media formats

Audio and video support is split between code Filewirl ships and codecs your system already has.

## What ships with Filewirl

`filewirl-media` is a minimal build of FFmpeg 8.1.4 with LAME, Opus and libvpx. It is configured with `--disable-everything` and then only the open formats:

- reads VP8, VP9, MP3, Vorbis, Opus, FLAC, ALAC, PCM, MJPEG, PNG and GIF
- writes VP9, MP3, Opus, FLAC, ALAC, PCM, MJPEG, PNG and GIF

Filewirl's own sound decoder also reads AAC-LC, which covers most M4A files and phone video soundtracks.

## H.264, HEVC, AAC and ProRes

These are not in the media engine. Filewirl uses what is on the computer, in this order: its own engine if it can do the job, then the system, then an FFmpeg you installed. One exception: on Windows, an H.264 video with a quality, bitrate or size you chose goes to an installed FFmpeg first if it has libx264, because Windows' encoder can't hold a low rate.

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Open H.264 | AVFoundation | Media Foundation | Installed FFmpeg |
| Open HEVC | AVFoundation | Media Foundation with HEVC Video Extensions | Installed FFmpeg |
| Save H.264 | `avconvert` | Media Foundation | FFmpeg with libx264 or libopenh264 |
| Save HEVC | `avconvert` | A Windows or graphics card encoder, or FFmpeg | FFmpeg with libx265 |
| Save ProRes (MOV) | `avconvert` | Installed FFmpeg | Installed FFmpeg |
| Save AAC and M4A | `afconvert` | Media Foundation | Installed FFmpeg |

Settings › Advanced shows which of these your computer has. An installed FFmpeg is found on `PATH` and in the usual folders. Filewirl never downloads one.

## HEIC photos

A HEIC photo is an HEVC picture, so the same patents apply. macOS opens and saves it without anything extra. Windows needs Microsoft's HEIF Image Extensions and HEVC Video Extensions. Linux needs libheif with its HEVC plugins, and some distributions no longer install the plugin by default (Ubuntu 26.04 is one).

We looked again in December 2026 at shipping a decoder for Windows and Linux. The code is available under LGPL, but the HEVC patent pools are still active and license whoever distributes a decoder. Filewirl is free and has no such licence, so it uses the codec your system provides and says what is missing. AVIF is included everywhere and is about as small.

## Limits

- On a Mac without FFmpeg, MP4, MOV and M4V take a size preset only. Quality, bitrate and target size need FFmpeg, because Apple's converter has no such setting.
- A clip that is already smaller than the chosen preset may come out of Apple's converter unchanged.
- Converting WebM, MKV or AVI to MP4 on a Mac goes through a large temporary file. Filewirl checks for free space first.
- HDR video is saved as standard 8-bit without tone mapping.
- A bitrate is a target. Noisy footage can land above it. Windows' own H.264 encoder rarely goes below about 1,000 kbps at 720p. The result says so when it is well above the bitrate you chose.
- HE-AAC, in `.aac`, M4A and video files, needs macOS, Windows or an installed FFmpeg. Without one the file is refused, because only the lower half of its sound could be read.
- MPEG-4 films in AVI open on a Mac when they use the simpler kind of MPEG-4. Those with B-frames, as many DivX and Xvid films have, need FFmpeg.
- VP9 encoding runs on the CPU.

## Replacing the engine

`filewirl-media` is an ordinary file next to the app. You can build your own with `scripts/build-media-engine.sh`, which holds the pinned sources, their checksums and the configure line, and put it in the same place. Each release also attaches the sources as `media-engine-sources.tar.gz`.

## Licences and patents

FFmpeg and LAME are LGPL, Opus and libvpx are BSD. [MEDIA-ENGINE.md](../assets/licenses/MEDIA-ENGINE.md) lists the versions and what a release has to include.

A copyright licence is not a patent licence. H.264, HEVC and AAC are licensed through patent pools. That is why Filewirl ships no H.264 or HEVC code and no AAC encoder. The AAC-LC decoder comes from [symphonia](https://github.com/pdeljanov/Symphonia) under MPL-2.0, which does not cover other parties' patents. VP9 comes with a patent grant from Google, though others have claimed patents on it. None of this has been reviewed by a lawyer. If you redistribute Filewirl, check what applies where you are.
