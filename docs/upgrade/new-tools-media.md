# Media and file tools added in the upgrade (engine and CLI)

Items 7 to 12 of the build list in the competitor gap analysis. Studio screens
are not part of this work: the new tools are not in `toolRegistry.json`, and the
new settings on existing tools are not yet shown. This page gives the UI work
the request types.

All file tools take the usual `FileToolRequest` (`protocol: 1`,
`operation: "file_tool"`, `tool`, `inputs`, `output_dir`, `options`). Inputs are
never changed, outputs never overwrite, and every output is read back before it
is published. Unused settings are refused.

## Image size targets (`convert`, `compress`)

`Options.target_bytes` now also works for AVIF, with `min_quality` (default 40)
and `allow_downscale`. JPEG and lossy WebP are unchanged. A target that cannot
be met returns `target_unreachable` and writes nothing.

CLI: `filewirl convert photo.png --to avif --target-size 200KB --allow-downscale`
(KB is 1,000 bytes; presets are just values such as 100KB, 200KB, 500KB, 1MB).

Limits: AVIF encoding is slow and a target takes several encodes. PNG and HEIC
cannot target a size. `capabilities` now reports `supports_target_bytes` for
AVIF.

## `pdf-target-size`

Options: `target_bytes` (required), `min_quality` (20 to 95, default 30),
`password`. One output per input, `NAME-compressed.pdf`.

It runs the existing PDF writer at lossless, then (quality, longest side)
85/3000, 70/2000, 50/1400, 40/1100, 30/800 and 20/600, skipping steps below
`min_quality`, and keeps the first result that fits. It does not touch
`pdf_tools.rs`. Text and fonts are never removed, so a PDF that is large for
other reasons is reported as not fitting. A protected input is written without
protection, as Compress PDF does.

## `media-strip`

Options: `keep_title_artist`, `keep_cover` (both default false). Batch; one
`NAME no metadata.EXT` per input; `notices` lists what was removed and kept.

| Format | Method | Needs the media engine |
| --- | --- | --- |
| MP4, MOV, M4V, M4A, 3GP | index rewritten, sound and picture chunks copied byte for byte | no |
| MP3, AAC | ID3v1, ID3v2, APE and Lyrics3 tags cut off | no |
| FLAC | metadata blocks rebuilt, frames copied | no |
| WAV, AIFF, CAF | chunks filtered | no |
| MKV, WebM, Ogg, Opus | stream copy | yes |

Removed from movies: user data and `meta` boxes (including location), XMP,
timed metadata tracks, chapter title tracks, and creation dates. The gapless
entry `iTunSMPB` is kept because players use it to trim.

Limits:

- Data inside the coded streams (for example an encoder's settings string in
  H.264 or AAC) is not touched.
- AVI and fragmented movies are refused.
- Cover art cannot be kept in MKV, WebM, Ogg, Opus, WAV, AIFF or CAF.
- The title and artist cannot be kept in AAC files without an ID3 tag (there is
  nowhere else for them).
- MKV and WebM also lose chapters, attachments and track names and languages.
- Track names in movies are removed even when the title is kept.
- WAV `cue ` and `smpl` markers are kept for playback; their text labels are
  removed.

## Loudness normalisation (`audio-convert`, `audio-merge`, `video-audio`)

New option `loudness`: a target in LUFS from -36 to -8 (UI presets -14, -16,
-23, custom). "Off" is no setting and "peak" is the existing `normalize`. It
cannot be combined with `normalize` or `gain_db`.

One gain is applied to the whole file (no limiter or compression), held back so
the true peak stays at or below -1 dBTP; the notice says when the target was
not reached. `notices` gives the loudness and true peak before and, measured on
the saved file, after. Lossy formats can move the peak slightly from the
ceiling. Silence and recordings under 0.4 seconds are left unchanged.

Uses `ebur128` 0.1.11 (MIT); `cargo deny check` passes.

## Video speed (`video-convert`)

`speed` from 0.5 to 2 (UI presets 0.5, 0.75, 1.25, 1.5, 2). Sound keeps its
pitch; `mute` drops it. `start` and `end` are in the source's seconds. Needs the
media engine. The picture is re-encoded.

On macOS without an installed FFmpeg, MP4, MOV and M4V are written by Apple's
converter. There, speed works for WebM, MKV and AVI sources only; for an MP4,
MOV or M4V source it is refused, like the other engine settings, and WebM or MKV
output is offered instead.

## `video-add-audio`

`inputs`: exactly `[video, audio]` (the audio may be any file with sound).

| Option | Meaning |
| --- | --- |
| `audio_mode` | `replace` (default) or `mix` |
| `gain_db` | volume of the added audio, -60 to 30 |
| `original_gain_db` | volume of the video's own sound when mixing |
| `offset` | seconds into the video where the added audio starts; negative skips that much of it |
| `loop_audio` | repeat until the video ends; otherwise silence follows |
| `to` | `mp4`, `mov`, `m4v`, `webm`, `mkv`; default is the source's, or MKV |
| `name` | output name; default `NAME with audio` |

The picture is always copied, never re-encoded; the output is as long as the
video. A container that cannot hold the source's picture codec is refused with
advice to use MKV. Sound is written as stereo 48 kHz (surround is mixed down),
Opus in WebM and MKV, AAC in MP4, MOV and M4V. AAC comes from the engine or an
installed FFmpeg where it has an encoder, otherwise from macOS; without any,
MP4 is refused. Subtitles and extra sound tracks are not carried over. A mix
past full scale is clipped and reported. Videos of six hours or more are
refused. The sound is rendered to a temporary WAV first (about 690 MB an hour).

## Small additions

- `file-report` with more than one file: total size, ten largest files and
  folder totals in `notices` and at the end of the text report. Only chosen
  files are counted. CSV and JSON are unchanged.
- Search keywords for encryption, PDF metadata, loudness, video speed and
  folder size.
- Encryption was not added: `archive-create` already writes AES-256 ZIP and 7Z,
  also for a single file, and PDF has its own protection. No dependency and no
  size change for this.

## Not verified

- Windows and Linux: nothing was run there.
- HEVC picture copy in `video-add-audio`. Tests use VP9; H.264 into MP4 and
  MOV was checked once by hand on macOS.
- HEVC, rotated, HDR and real camera or phone files in `media-strip` (the test
  movie is H.264 and AAC made on macOS with location and QuickTime keys).
- Release binary size after adding `ebur128`.
- Third-party notices. The SBOM is updated, but `RUST-NOTICES.txt` and
  `STUDIO-RUST-NOTICES.txt` are not. Before a release, run
  `scripts/collect-notices.py` for both manifests. `dasp_frame` and
  `dasp_sample` ship no licence file, so the script needs an entry for where to
  read their text.
