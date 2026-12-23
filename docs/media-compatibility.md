# Media format and codec compatibility

Independent audit of Filewirl's audio and video tools, run on **one Mac**
(Apple M3, macOS arm64) on 14 December 2026. Everything the audit did not run
here is marked **not run here**; nothing was inferred from other platforms.

This page states what was measured. It is not legal advice and not a patent
or licence clearance (see "Licensing and patents").

## Method

- Engine: `scripts/build-media-engine.sh` with the default `open` profile, built
  from the pinned sources (FFmpeg 8.1.4, LAME 3.100, Opus 1.5.2, libvpx 1.15.2).
  `scripts/check-media-engine.py` passed ("matches the open profile"). The
  engine was placed beside a release build of the `filewirl` command line, as in
  a shipped app. The 7.3 MB engine has no H.264, HEVC, AAC, MPEG-4 or ProRes
  code.
- Test media was generated with PyAV (FFmpeg libraries in a Python virtual
  environment, separate from Filewirl's engine) from a fixed seed: a two-channel
  tone, chirp and noise signal, and 1280x720 or 640x360 30 fps pictures with a
  moving block, gradient and fixed noise texture. The texture is deliberately
  hard to compress, so lossy PSNR and SSIM here are lower than for ordinary
  footage.
- Every output was read back with PyAV, never with Filewirl's own readers:
  codec name, container, duration, stream count, rate, channels, size, frame
  rate, measured bitrate. Audio is compared by signal-to-error ratio (SNR) after
  a lag search; video by PSNR and SSIM on every fifth frame.
- Decode and encode are tested separately. Decode: the source goes to a
  lossless sink (WAV, or PNG pictures) and is compared with PyAV's own decode of
  the same source. Encode: a decodable source goes to the target and the result
  is judged by PyAV and against the source.
- The harness is `scripts/audit-media.py` (with `scripts/media_audit_lib.py`),
  needs `pip install av numpy scikit-image soundfile`, and writes JSON per
  section. All figures below come from its last full run after the fixes in
  this branch, except where a row says "before the fix".
- Two scenarios on this Mac. **Default**: no FFmpeg on the PATH, which is what a
  fresh Mac has. **With FFmpeg**: a folder on the PATH holding an `ffmpeg` that
  is the project's internal *extended* engine build, standing in for a Homebrew
  FFmpeg. It is not a real Homebrew FFmpeg, so results for that route show how
  Filewirl behaves with an FFmpeg that has H.264, HEVC, AAC and VideoToolbox,
  not what a particular distribution's build does.

## Changed since this audit (0.8.0)

The audit found that a Mac without FFmpeg refused H.264, HEVC, MPEG-4 and ProRes
in every tool except Convert video to MP4, MOV or M4V. That is no longer so:
macOS's own decoders now feed the bundled engine. Where the matrices below say
such an input is "refused", "Convert video only" or "VP9 sources only" on a
default Mac, they record the audit, not 0.8.0. The new route is checked by
`crates/core/src/files/codec_tests.rs` (1080p, 10-bit HDR HEVC, `hev1`, phone
codecs in MKV, colours to the last row, trimming, joining) and by the two matrix
scripts in `scripts/`. DivX-style MPEG-4 in AVI still needs an installed FFmpeg.

## What does the work on macOS

| Job | Default Mac | With an installed FFmpeg |
| --- | --- | --- |
| Decode MP3, FLAC, Vorbis, ALAC, AAC-LC, WAV, AIFF, CAF | Filewirl's Rust decoder (symphonia) | same |
| Decode Opus, and audio the Rust decoder cannot read | bundled engine (libopus), then `afconvert` for AAC it cannot read | same, then FFmpeg |
| Write WAV, FLAC | Filewirl's Rust code | same |
| Write MP3, Opus | bundled engine (LAME, libopus) | same |
| Write M4A, AAC, ALAC, AIFF, CAF | `afconvert` (Apple's encoders) | same (FFmpeg only if `afconvert` is missing) |
| Decode VP8, VP9, MJPEG, GIF video | bundled engine | same |
| Decode H.264, HEVC, MPEG-4, ProRes video | AVFoundation, in every video tool (from 0.8.0): `avf.rs` pipes pictures into the bundled engine, or `avconvert` reads the file for a plain conversion | FFmpeg, for every video tool |
| Write VP9 WebM or MKV, GIF | bundled engine (libvpx) | same |
| Write H.264/AAC MP4, MOV, M4V | `avconvert` size presets. For edits, or a WebM, MKV or AVI, the engine first writes a temporary Motion JPEG movie (applying trim, crop, rotate, flip, shape, speed, frame rate, mute), then `avconvert` saves it. `quality`, `video_bitrate` and `target_bytes` are refused | FFmpeg `h264_videotoolbox` with `aac`, with all settings |
| Write HEVC, ProRes | `avconvert` presets (`hevc-1080p`, `hevc-2160p`, `hevc-best`, `prores`) | same (the FFmpeg route never writes HEVC) |

`system_codec.rs` is only the HEIC (image) codec bridge and has nothing to do
with video or audio; the H.264, HEVC and AAC routes are in `files/system_video.rs`
and `files/media.rs`.

## Audio matrix

Decode: each source to WAV by `audio-convert`; SNR is against PyAV's decode of
the same file (higher is closer; about 85 dB is the 16-bit rounding floor).
Encode: a 16-bit 44.1 kHz stereo WAV to each target at default settings; SNR is
against the source WAV. Lossy SNR on this noisy test signal is low by design
and is only useful for comparing settings.

| Format / codec | Decode (macOS, verified) | Encode (macOS, verified) | Windows | Linux |
| --- | --- | --- | --- | --- |
| WAV PCM 16 and 24 bit | yes: 96.0 dB (16), 200 dB identical (24); 24-bit stays 24-bit | yes: 96.0 dB | not run here | not run here |
| FLAC | yes: 96.0 dB | yes: lossless, same 96.0 dB as the WAV, 1,109 kbps | not run here | not run here |
| MP3 | yes: 84.6 dB, duration exact | yes: 194.7 kbps at default 192; 20.6 dB | not run here | not run here |
| Ogg Vorbis (libvorbis) | yes: 84.8 dB | not offered (no Vorbis output) | not run here | not run here |
| Ogg Vorbis from FFmpeg's experimental encoder | **second channel wrong: 12.1 dB** (first channel exact); see defects | not offered | not run here | not run here |
| Opus (`.opus`) | yes: 80.0 dB | yes: Ogg Opus, 48 kHz, 154.7 kbps at default 128 | not run here | not run here |
| AAC-LC in M4A / ADTS / MP4 / MOV / MKV | yes: 84.8 dB; length exact after the fix | yes (`afconvert`): 267.8 kbps at default 256; 27.8 dB | not run here | not run here |
| HE-AAC | not tested (no encoder available here to make a sample) | n/a | not run here | not run here |
| ALAC | yes: 84.8 dB | yes (`afconvert`): lossless, 96.0 dB | not run here | not run here |
| AIFF | yes: 96.0 dB | yes: 96.0 dB | not run here | not run here |
| CAF | yes: 96.0 dB | yes: 96.0 dB | not run here | not run here |
| Soundtrack of MP4, MOV, M4V, MKV, WebM | yes, all 11 test files (AAC, Opus, PCM in those containers): 80.3 to 132.2 dB | n/a | not run here | not run here |

`video-audio` wrote every one of the nine audio formats from both a WebM (VP9
and Opus) and an MP4 (H.264 and AAC): 18 of 18 succeeded, codec and rate as
expected.

Other audio tools, default Mac:

| Tool | Result |
| --- | --- |
| `audio-merge` | WAV plus FLAC: 10.00 s from two 5.00 s files. WAV plus MP3 saved as MP3 at 128 kbps: 128.8 kbps, 10.00 s |
| `audio-split` | 5 s into parts of 2 s: 3 parts of 2.0, 2.0, 1.0 s |
| `audio-tags` | title and artist written and read back in MP3, M4A, FLAC, Ogg Vorbis and Opus; the audio is unchanged (identical samples, 200 dB) |

## Audio settings (measured)

| Setting | Values tried | Measured result |
| --- | --- | --- |
| `bitrate`, MP3 | 64, 128, 192, 320 | 64.9, 129.8, 194.7, 324.4 kbps (within 1.5%); SNR 14.3, 17.3, 20.6, 24.9 dB |
| `bitrate`, Opus | 32, 64, 128, 256 | 49.5, 89.0, 154.7, 281.5 kbps: 10 to 55% above the target (VBR, Ogg overhead, hard test signal); SNR 12.0, 15.6, 19.5, 24.3 dB |
| `bitrate`, AAC | 64, 128, 192, 256 | 71.3, 136.4, 200.1, 267.8 kbps (4 to 11% above); 44.1 kHz kept; SNR 15.7, 19.2, 22.1, 27.8 dB. 32 kbps is not possible for 44.1 kHz stereo: saved at the encoder's own rate with a notice (136.4 kbps) |
| `sample_rate`, WAV | 8,000, 22,050, 48,000, 96,000 | file rate matches in all four. Pure tones (440 Hz to 15 kHz, 12 combinations) came out at amplitude 0.5000 and a residual of -84.6 to -86.2 dB, which is the 16-bit floor, and the exact length |
| `sample_rate`, M4A | 22,050, 48,000, 96,000 | 22,050 and 48,000 as asked; 96,000 saved at 48,000 with a notice (AAC limit) |
| `channels` | 1, 2; 2 from a mono source; 5 | 1 and 2 channels as asked; mono to stereo works; 5 gives a 5-channel WAV (1 to 8 is allowed) |
| `start`, `end` | 1 to 3 s, 2 s on, to 1.5 s, 4.9 to 9 s | durations 2.0, 3.0, 1.5, 0.1 s; content equals the same slice of the source (96 dB); a start past the end is refused |
| `gain_db` | -12, +6 | RMS changes -12.00 and +5.95 dB |
| `normalize` | on | peak -1.003 dBFS (source -3.6) |
| `fade_in`, `fade_out` | 1 s each | first and last 0.1 s are 24.4 dB quieter, the middle is unchanged (0.0 dB) |
| `speed` | 0.5, 2, 3 | 9.98, 2.50, 1.67 s from 5.00 s (expected 10.00, 2.50, 1.67) |
| `remove_silence` | 2 s gap in 4 s | 2.2 s left, notice "1.8 seconds of silence removed" |
| Invalid values | bitrate 5, rate 5, speed 9, gain 99, start 3 end 1, start -1 | all refused with a plain message (start -1 was silently accepted before the fix) |

## Video matrix

Decode (lossless sink): `video-frames` to PNG, compared with PyAV's decode of
the same source. 100 dB means the pixels are identical. Where Filewirl cannot
open the codec itself the second row uses Convert video to MP4 (Apple's
converter) at the `best` preset and reports PSNR of the result against PyAV's
decode of the source. An H.264 source at or below the preset size comes out
bit-identical (100 dB, same bitrate), so that row proves the decode and shows
that the converter did not re-encode.

| Codec / container | Decode, default Mac | Decode, with FFmpeg | Encode, default Mac | Encode, with FFmpeg |
| --- | --- | --- | --- | --- |
| VP9 in WebM, MKV, MP4 | yes: 100 dB (engine) | yes: 100 dB | yes: WebM and MKV, VP9 + Opus, 38.96 dB / SSIM 0.943 at default | same |
| VP8 in WebM | yes: 100 dB | yes: 100 dB | not offered (no VP8 encoder) | not offered |
| MJPEG in AVI | yes: 100 dB | yes: 100 dB | no (MJPEG used only for stills) | no |
| GIF | read by `video-gif-edit` | same | yes, from video: 852x480, 12.5 fps, 3.0 s | same |
| H.264 in MP4, MOV, M4V, 3GP | `video-frames`, merge, WebM and MKV output: **refused** (no decoder; the message names H.264 and FFmpeg). Split to MP4, MOV, M4V: yes via `avconvert` (parts bit-identical, 99 dB). Convert video to MP4, MOV, M4V: yes via `avconvert`, 100 dB | yes in every tool: 100 dB | yes, MP4, MOV, M4V through `avconvert` presets, H.264 + AAC | yes, `h264_videotoolbox`, all settings |
| H.264 in MKV | refused | yes: 100 dB | MKV output refused | yes: H.264 + AAC |
| HEVC in MP4 (hvc1) | Convert video only, via `avconvert`: 28.0 dB, 2,781 kbps | yes: 100 dB | HEVC out: presets only (`hevc-*`): 28.1 dB, 7,536 kbps from the test clip | same (no FFmpeg HEVC route) |
| MPEG-4 Part 2 in MP4, AVI | Convert video only: 29.5 dB | yes: 100 dB | not written | not written |
| ProRes in MOV | Convert video only: 27.3 dB | yes: 100 dB | ProRes out: `prores` preset, MOV, 28.0 dB | same |
| AAC in video | yes (Rust decoder) | yes | yes (`afconvert` via `video-audio`; `avconvert` in MP4) | yes |

Why the PSNR values for HEVC, MPEG-4 and ProRes sources are near 28 dB: those
rows re-encode to H.264 at Apple's "best" preset, from a noisy clip, so they
measure the re-encode, not the decoder. Decoder exactness is the 100 dB rows
(through FFmpeg), which compare against PyAV's FFmpeg decode.

### Encode results by target (1280x720 source, default settings)

| Case | Default Mac | With FFmpeg |
| --- | --- | --- |
| VP9 source to WebM | VP9 + Opus, 5,556 kbps, 38.96 dB, SSIM 0.943, 3.01 s | same |
| VP9 source to MKV | VP9 + Opus, same figures | same |
| VP9 source to GIF | GIF, 852x480, 12.5 fps | same |
| VP9 source to MP4, MOV, M4V | H.264 + AAC through a temporary Motion JPEG movie (v1.0 audit): 640x360 source 27.5 dB (min) / 27.8 dB (mean) against the source at the default preset, noisy test clip | H.264 + AAC, 6,102 kbps, 35.1 dB, SSIM 0.859 (works after the routing fix) |
| H.264 source to MP4, MOV, M4V | H.264 + AAC, 5,063 kbps, 100 dB (no re-encode at 720p) | same (still Apple's converter) |
| H.264 source to MKV | refused | H.264 + AAC, 6,072 kbps, 35.7 dB |
| H.264 source to WebM | refused | VP9 + Opus, 3,371 kbps, 39.6 dB |
| H.264 source, `hevc-1080p` | HEVC + AAC, 7,536 kbps, 28.1 dB | same |
| H.264 source, `prores` to MOV | ProRes + PCM, 75,469 kbps, 28.0 dB | same |
| HEVC source to MP4 | H.264 + AAC, 8,226 kbps, 27.7 dB | same |

## Video settings (measured)

WebM output (engine path) from a 1280x720 VP9 source, PSNR against the source
unless the row says "against the changed source" (the harness applies the same
change to the reference with numpy, so the figure checks geometry, not only
size).

| Setting | Values | Measured result |
| --- | --- | --- |
| `quality` | smaller, balanced, high | 787, 2,577, 5,556 kbps; 32.6, 36.1, 39.0 dB; SSIM 0.697, 0.888, 0.943 |
| `video_bitrate` | 300, 1,000, 3,000, 8,000 | 606, 1,596, 3,590, 8,334 kbps total (includes 96 kbps Opus): video about 510, 1,500, 3,494, 8,238. A target, overshot on hard material: +70% at 300, +3% at 8,000. PSNR 32.0, 34.2, 37.4, 41.2 dB |
| `preset` (size) | small, 480p, 540p, 720p, 1080p, 2160p, best, medium | 852x480, 852x480, 960x540, 1280x720 and unchanged (never enlarged) for 720p, 1080p, 2160p, best, medium |
| `fps` | 5, 15, 24, 60 | 5.0, 15.0, 24.0, 60.0 fps and 15, 45, 72, 180 frames in 3.01 s |
| `crop` | top 20, right 40, bottom 60, left 80 | 1160x640; 37.7 dB against the changed source |
| `rotate` | 90, 180, 270 | 720x1280, 1280x720, 720x1280; 38.9 dB against the rotated source (clockwise) |
| `flip` | horizontal, vertical | 38.9 dB against the flipped source |
| `aspect` | 1:1, 9:16, 21:9, crop or pad | crop: 720x720 (38.9 dB against the centred crop), 404x720, 1280x548; pad: 1280x1280, 1280x2276, 1680x720 (sizes only checked) |
| `start`, `end` | 1 to 2 s; from 2.5 s | 1.01 s and 0.51 s; 39.4 and 40.4 dB against the same frames of the source; start past the end refused |
| `mute` | on | audio stream gone, picture identical (38.96 dB) |
| Invalid values | fps 0 and 500, rotate 45, flip diagonal, crop with 2 numbers, preset 8k, quality ultra, bitrate 5, aspect 7:3, start -1, end before start | all refused with a plain message |

MP4 output on a **default Mac** (Apple's converter):

| Setting | Result |
| --- | --- |
| `preset` | 480p gives 640x360 at 2,776 kbps; 720p, 1080p and best leave a 720p clip unchanged (5,063 kbps, 100 dB); medium 568x320 at 876 kbps; small 224x128, 15 fps, 159 kbps |
| `start`, `end` | 1.0 to 2.0 s gives 1.00 s, 30 frames, 100 dB |
| `fps`, `mute`, `crop`, `rotate`, `flip`, `aspect`, `start`, `end` on an **MP4, MOV or M4V source** (from 0.8.0) | apply, checked by `scripts/test-settings-matrix.py`: sizes, frame counts, mirrored picture and missing sound are read back with PyAV. The audit of 14 December 2026 found them refused |
| `fps`, `mute`, `crop`, `rotate`, `flip`, `aspect`, `start`, `end` on a **WebM, MKV or AVI source** (v1.0 audit) | apply, measured: crop 10/20/30/40 on 640x360 gives 580x320; rotate 90 gives 360x640; aspect 1:1 crop gives 360x360; fps 10 gives 30 frames from 3 s; mute leaves no audio stream; flip horizontal mirrors the picture; 1 to 2 s gives 1.0 s |
| `quality`, `video_bitrate`, `target_bytes` | refused, with the reason: Apple's converter takes a size preset only, and nothing in Filewirl can make it apply a rate |

MP4 output **with FFmpeg** (`h264_videotoolbox`): `quality` smaller 1,524 kbps
(31.4 dB); `video_bitrate` 1,000 gives 1,228 kbps total (about +10% video);
`fps` 15 gives 15.0 fps and 45 frames; `mute`, `crop` (1160x640) and `rotate`
(720x1280) work.

### Other video tools

| Tool | Default Mac | With FFmpeg |
| --- | --- | --- |
| `video-split` | WebM: 3 parts of 1.01 s from 3.01 s. **MP4, MOV, M4V (v1.0 audit): works** through `avconvert --start/--duration`: a 2 s H.264 clip in 1 s parts gives two parts of 25 frames, pixel-identical to the source (99 dB); a WebM source goes through the temporary Motion JPEG movie first (3 parts of 1.0 s, 30 frames each, 27.5 dB, noisy clip) | MP4 works |
| `video-merge` | two VP9: 6.01 s, VP9 + Opus. **MP4 from WebM, MKV or AVI inputs (v1.0 audit): works** (two 3 s clips give one 6.0 s H.264 + AAC file). **MP4 from H.264 inputs: refused** by design: joining needs a decoder, Apple's converter converts one file at a time, and the engine has no H.264 decoder. The message says "uses H.264 ... Install FFmpeg" | MP4 works |
| `video-frames` | JPG and PNG, 1 picture; 2 per second gives 6 pictures; start 1 s works. VP9 sources only | all codecs |
| `video-audio` | 18 of 18 | 18 of 18 |
| `video-mute` | MP4, MOV, M4V, 3GP, WebM, MKV: audio stream gone, picture 100 dB identical. AVI refused (not in the tool's inputs) | same |
| `video-gif-edit` | `size` 320 gives 320x180; `speed` 2 halves the length (1.5 s, 20 fps); `fps` 5 and `colors` 16 halve the bytes (5.0 MB to 2.5 and 2.8 MB) | same |

## Hardware acceleration

- The bundled open engine has none: `-hwaccels` lists nothing. VP9 encoding and
  all decoding in it are software.
- Convert video to MP4, MOV, M4V uses Apple's `avconvert`. Apple's framework
  chooses VideoToolbox hardware or software internally; this audit could not
  observe which, so no claim is made.
- With an installed FFmpeg, Filewirl uses `h264_videotoolbox` with `-allow_sw 1`,
  which prefers hardware and falls back to software. On this M3 the internal
  extended engine's `h264_videotoolbox` and `hevc_videotoolbox` encoded a
  1280x720 clip **without** `-allow_sw` (hardware only), so hardware VideoToolbox
  encoding is present on this machine. That test used the extended build run by
  hand, not the release code path. FFmpeg-based decoding does not request
  `-hwaccel` videotoolbox, so decoding there is software.
- Windows (Media Foundation, `h264_mf`, `aac_mf`) and Linux routes: **not run
  here**.

## Licensing and patents

- The engine is a separate executable (`filewirl-media`), LGPL 2.1 or later,
  with LAME (LGPL), Opus (BSD) and libvpx (BSD plus patent grant). **Replaceable,
  verified:** the same release `filewirl` binary refused H.264 with the open
  engine beside it and decoded it after the file beside it was swapped for a
  different build. Nothing else on the PATH is used for the engine; an installed
  FFmpeg is used only for jobs the engine cannot do.
- The open profile contains no H.264, HEVC, AAC, MPEG-4 or ProRes code. On a
  default Mac those formats are reached only through Apple's own tools
  (`avconvert`, `afconvert`) and Filewirl's pure-Rust AAC-LC decoder
  (symphonia, MPL-2.0).
- **Documented uncertainty, not legal clearance.** H.264, HEVC and AAC are
  licensed through patent pools. No lawyer has reviewed whether using Apple's
  codecs through their public interfaces, or decoding AAC in Filewirl's own
  decoder, needs a licence from the application's distributor. VP9 also has
  third-party pool claims that Google's grant does not cover. See
  `docs/media-redistribution-review.md` for the owner decisions that remain open.

## Defects found

Fixed before the v1.0 audit, with tests (`cargo test -p filewirl-core`):

1. **AAC priming not removed.** M4A and MP4 AAC decoded about 40 to 66 ms too
   long with leading silence (2,112 frames after Apple's encoder, 1,024 after
   FFmpeg's). Filewirl's own M4A output read back as 5.04 s from a 5.00 s source,
   and the AAC track of an MP4 read back 40 ms long. Now the `iTunSMPB` tag or
   edit list is applied (`files/media/gapless.rs`): 5.00 s and 3.00 s.
2. **AAC sample rate lowered silently.** `afconvert` lowered the rate when the
   bitrate was low: 64 kbps stereo at 44.1 kHz was saved at 32 kHz, 48 kbps at
   24 kHz, 32 kbps at 12 kHz. The rate is now pinned; a bitrate the encoder cannot
   give at that rate falls back to its own choice with a notice, and 96 or 192 kHz
   input is saved at 48 kHz with a notice.
3. **Negative or non-numeric `start` and `end` ignored without a word** in audio
   and video. Now refused: "Times must be zero or more seconds."
4. **Convert video from WebM, MKV or AVI to MP4, MOV, M4V failed even with an FFmpeg
   installed**: it went to Apple's converter, which reads only MP4, MOV, M4V and
   3GP. It now goes to the engine and the installed FFmpeg (VP9 to MP4: H.264 +
   AAC, 35.1 dB).
5. The `channels` setting's comment said 1 or 2; the code accepts 1 to 8.

Fixed in the v1.0 audit (this branch), each with a test that fails without the fix:

6. **WebM, MKV, AVI to MP4, MOV, M4V on a default Mac was refused.** Now the
   engine writes a temporary Motion JPEG and PCM movie beside the output (applying
   trim, crop, rotate, flip, shape, frame rate and mute), Apple's converter saves
   it as H.264 + AAC, and the temporary file is removed. Measured on this Mac with
   no FFmpeg: WebM, MKV (copy of the same streams) and MJPEG AVI all gave H.264 +
   AAC of the source's size and length (3.0 s, 640x360, 30 fps) in about 2.3 s for
   3 s of 640x360 noise. **Cost:** the temporary movie is large: 7.2 MB for those
   3 s (about 2.4 MB per second of 640x360 noise, roughly 0.35 bytes per pixel; plain
   footage is smaller). Pictures larger than the 1080p presets are reduced to
   1080 first so a 4K source does not need four times the space. Filewirl checks
   free space in the destination folder first (estimate: 0.4 bytes per pixel per
   frame plus 200 kB per second, plus 1 GB spare) and refuses with the figures
   instead of failing partway. About 1 to 1.5 GB per minute at 1080p, 30 fps.
7. **MP4, MOV, M4V split on a default Mac was refused** ("Choose a video format
   this computer can write"). Now it uses Apple's converter for each part
   (`--start`, `--duration`), from the source directly or from the temporary movie.
   **Merge to MP4 from WebM, MKV, AVI works** through the engine; merge of H.264
   inputs on a default Mac stays impossible (no decoder anywhere in Filewirl for
   it) and now says so, naming H.264 and FFmpeg, instead of the generic message.
8. **The HEVC error blamed the file.** Apple's converter reports "invalid
   configuration (preset name ...)" for a healthy HEVC file whose sample tag is
   `hev1`, and Filewirl turned that into "This file couldn't be processed. It may be
   damaged." Now: the message names the tag ("stored with the sample tag hev1, which
   Apple's converter on this Mac does not open (it opens hvc1). The file is not
   necessarily damaged"), says what to do (install FFmpeg, or re-save with
   `-tag:v hvc1`), and still includes Apple's own words. For any other refusal by
   Apple's converter it names the codec tag and the preset and says this does not
   prove the file is damaged. With an FFmpeg installed Filewirl no longer stops: it
   hands that file to the FFmpeg route, verified below (hev1 and hvc1 both convert).
9. **Opus `bitrate` overshoot.** libopus's default unconstrained VBR gave 49.9 kbps
   for a request of 32 (+56%) on a 10 s tone and noise test file. Filewirl now
   writes Opus with constrained VBR (`-vbr constrained`): requests of 32, 64, 128
   and 256 kbps measured 33.0, 65.4, 130.0 and 258.5 kbps (all within +3.1%) on that
   file, and 26.2, 65.3, 129.8, 258.6 on white noise (white noise is cheap at the
   lowest rate, so it comes in under).
10. **`video_bitrate` overshoot with an FFmpeg.** On noisy 640x360 footage,
    VideoToolbox gave 879 kbps for a request of 300 (+193%) and 3,545 for 3,000;
    libx264 gave 374 and 4,356 on Debian 12. Filewirl now caps VideoToolbox at the
    target up to 1,500 kbps and at one and a half times it above (a tight cap
    starves the picture above that: 30% under at 3,000) and gives libx264 a cap at
    one and a half times the target with a two-second buffer (a one-second buffer
    at exactly the target undershot: 110 kbps for 300). Measured after:
    VideoToolbox 287 and 3,043 kbps, libx264 (Debian 12 FFmpeg) 299 and 3,484
    kbps (300 and 3,000 requested). One clip, one resolution: other footage will land
    differently, so the request remains a target, not a guarantee.
11. **Vorbis decoded to a 24-bit WAV from Matroska** (a container may declare a
    bit depth; lossy codecs have none). Vorbis, AAC, MP3, MP2, MP1 and Opus now always
    give 16-bit. Same fix for defect 14 below.

Investigated and **not a Filewirl defect**:

12. **"Vorbis second channel wrong."** Earlier this audit reported that a stereo
    Ogg Vorbis written by FFmpeg's experimental native encoder decoded with a wrong
    second channel (12.1 dB). Re-measured against the reference decoder (libvorbis
    through `oggdec`, Debian 12 container): **Filewirl matches libvorbis on both
    channels (85.4 dB on that file)**; PyAV's FFmpeg decoder is the one that
    differs on the second channel (7.3 dB against libvorbis). FFmpeg's native Vorbis
    *encoder* also writes a poor second channel (9 to 11 dB against the original
    whichever decoder reads it). For a normal libvorbis stereo file (440 Hz left,
    660 Hz right, `crates/core/tests/fixtures/vorbis`): Filewirl's Ogg decode is
    16-bit, 88,200 frames, and matches libvorbis to 77.3 and 77.4 dB on the two
    channels; the Matroska copy matches to 74.0 and 74.1 dB. The one measured
    difference is length: the Matroska copy reads 88,640 frames (440 more, 10 ms)
    where FFmpeg reads 88,200, because Filewirl's Matroska reader gives Vorbis no
    end trim. The engine's own FFmpeg decoder (used when Filewirl's reader cannot
    open a file) has the second-channel problem for streams from FFmpeg's experimental encoder.

Found and not fixed:

13. **MP4, MOV, M4V conversion of H.264 at or below the preset size does not
    re-encode** (output 5,063 kbps from a 5,063 kbps source, identical pixels).
    "Compress" on a 720p clip with the default 1080p preset therefore saves
    nothing and says nothing. Smaller presets do compress. Parts made by split are
    bit-identical for the same reason.
14. `video-gif-edit` accepts and ignores a `preset` setting (it takes `size`).
15. **Vorbis from Matroska is 10 ms too long** (defect 12). Not fixed: it needs an
    end trim that Filewirl's pinned Matroska reader (symphonia 0.6.1) does not give.
16. **Merge of H.264 MP4 on a default Mac, and `quality` / `video_bitrate` on MP4
    from a WebM, MKV or AVI there**: not possible without an installed FFmpeg;
    both refuse with the reason and the way forward.

## H.264 input: what really happens

Test clips: `crates/core/tests/fixtures/codecs/h264-aac.mp4` (made with Apple's
VideoToolbox H.264 and FFmpeg's AAC, synthetic picture and tone), plus clips written
here with PyAV's x264 and x265 (test fixtures only, nothing is committed or shipped
from them). All tools run on this Mac (macOS 27.2.1, arm64) with the open engine and
no FFmpeg; "with FFmpeg" is the project's internal extended engine on the PATH as
`ffmpeg`, which stands in for an installed FFmpeg (it has `h264_videotoolbox`, not x264).

| Tool, H.264 MP4 in | Default Mac (open engine, no FFmpeg) | With FFmpeg |
| --- | --- | --- |
| `video-convert` to MP4, MOV, M4V | works through Apple's converter | works through FFmpeg when settings are used |
| `video-convert` with crop, rotate, fps, mute, quality, bitrate | refused: the open engine cannot decode H.264 | works: measured below |
| `video-convert` to WebM, MKV | refused: "uses H.264, which Filewirl's open media engine doesn't include ... install FFmpeg" | works |
| `video-frames` | refused with the same message | works (PNG of the right size) |
| `video-split` to MP4 | works (Apple's converter): 2 parts of 25 frames, 99 dB | works: 3 parts of 1.0 s |
| `video-merge` to MP4 | refused, naming H.264 and FFmpeg | works: 2 s plus 3 s gives 5.01 s |
| `video-mute`, `video-audio` | work (no re-encode; AAC decoded by Filewirl) | work |

MP4 settings with an FFmpeg (macOS `h264_videotoolbox`, 1280x720 H.264 MP4 in): `quality`
smaller 411,908 bytes against high 927,334 on noisy 640x360 footage; `video_bitrate`
300 gives 289 kbps and 3,000 gives 3,051 kbps; `fps` 10 gives 30 frames from 3 s;
`mute` removes the audio stream; `crop` 10/20/30/40 gives 1220x680; `rotate` 90 gives
720x1280; `start` 1 to `end` 2 gives 1.0 s. Measured by PyAV on the written files.

## Codec routes by platform: what is verified

| Route | Verified where | What was verified | Not verified |
| --- | --- | --- | --- |
| macOS `avconvert`, `afconvert`, VideoToolbox | this Mac, physical | everything in the tables above | Intel Mac; other macOS versions; whether hardware encoding was used for `avconvert` |
| macOS with an installed FFmpeg | this Mac, internal extended engine as `ffmpeg` | the MP4 settings, split, merge, HEVC `hvc1` and `hev1` rows above | a real Homebrew FFmpeg (its encoders and options differ: x264 instead of VideoToolbox) |
| Linux: no system codec | Debian 12 container (aarch64) and GitHub Actions Ubuntu 24.04 | the open engine refuses H.264 and HEVC with the message that names the codec and tells the person to install FFmpeg (CI: `codec_tests` with `FILEWIRL_SYSTEM_FFMPEG=off`) | none in the open engine |
| Linux with the distribution's FFmpeg (`apt install ffmpeg`, with libx264) | Debian 12 container with Debian's FFmpeg, aarch64; CI Ubuntu 24.04 with FFmpeg 6.1.1 (`FILEWIRL_REQUIRE_CODEC_ROUTES=h264,hevc`, 5 tests pass) | MP4 quality, bitrate, fps, mute, crop, rotate, start and end; split and merge; H.264 and HEVC (`hvc1` and `hev1`) input, all measured by PyAV | x86_64; other distributions' FFmpeg builds |
| Windows Media Foundation | GitHub Actions `windows-latest`, run 49323451618, FFmpeg switched off (`FILEWIRL_SYSTEM_FFMPEG=off`), `FILEWIRL_REQUIRE_CODEC_ROUTES=h264` | 5 `codec_tests` pass: H.264 phone video is decoded by Windows and converted, split and joined through the bundled engine; the engine's `h264_mf` and `aac_mf` wrappers are in the open build | HEVC (needs Microsoft's HEVC Video Extensions; not required in CI, so not proven); a physical Windows machine; Windows on ARM; the pixel and audio quality of the output (CI checks that it decodes and has the right size, not a PSNR) |
| Windows with an installed FFmpeg | not run | | everything |

On Windows and Linux the audio and video tables in this page are not re-run: the
columns marked "not run here" above stay so, except for what this table lists.
H.264 input was *not* separately verified on Windows beyond the CI result above.

## Not verified here

- Windows and Linux audio and video tables: **not run here** (columns marked so);
  the codec routes that were run are in "Codec routes by platform".
- HE-AAC, AC-3, MPEG-2 and AV1 audio and video: no samples could be made.
- Real camera and phone files (rotation metadata, variable frame rate, 10-bit
  HDR): only generated clips were used.
- Long files, memory use and speed. Clips here are 3 to 5 seconds.
- Quality numbers use one noisy test clip and one tone-and-noise signal; they
  rank settings but do not predict ordinary footage.
- Whether Apple's converter used hardware.
- The Studio app's media screens: only the command line was driven.
