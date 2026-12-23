# 1.0.0-beta.1 tool verification

Measured on macOS (Apple silicon) with the release engine and the open media engine taken from the installed 0.7.0 app.
Windows and Linux were not run. The settings column was measured again on 2026-12-22 with a debug engine after the tool upgrades (215 verified, 0 failed, 4 unverified for want of FFmpeg or a JPEG XL reader). Sources: `sweep-all-tools.py`, `test-tool-matrix.py`, `test-settings-matrix.py`, `test-tool-limits.py`.

`n/r` means that harness has no case for the tool; it does not mean the check passed.

| Tool | Real file, damaged file | Declared formats without a test file | Settings verified / unverified | Large input |
| --- | --- | --- | --- | --- |
| `convert` | pass, pass | none | 18 / 1 | pass |
| `compress` | pass, pass | none | 4 / 0 | pass |
| `resize` | pass, pass | none | 5 / 0 | pass |
| `crop` | pass, pass | none | 1 / 0 | pass |
| `rotate` | pass, pass | none | 3 / 0 | pass |
| `adjust` | pass, pass | none | 8 / 0 | pass |
| `enhance` | pass, pass | none | 3 / 0 | pass |
| `watermark` | pass, pass | none | 8 / 0 | pass |
| `canvas` | pass, pass | none | 4 / 0 | pass |
| `metadata` | pass, pass | none | 1 / 0 | pass |
| `redact` | pass, pass | none | 3 / 0 | pass |
| `palette` | pass, pass | none | 1 / 0 | pass |
| `icons` | pass, pass | none | 1 / 0 | pass |
| `combine` | pass, pass | none | 5 / 0 | pass |
| `split` | pass, pass | none | 3 / 0 | pass |
| `images-pdf` | pass, pass | none | 4 / 0 | pass |
| `animation` | pass, pass | none | 1 / 0 | pass |
| `pdf-organize` | pass, pass | none | 2 / 0 | pass |
| `pdf-merge` | pass, pass | none | 2 / 0 | pass |
| `pdf-split` | pass, pass | none | 2 / 0 | pass |
| `pdf-images` | pass, pass | none | 1 / 0 | pass |
| `pdf-extract` | pass, pass | none | 1 / 0 | pass |
| `pdf-rotate` | pass, pass | none | 1 / 0 | pass |
| `pdf-compress` | pass, pass | none | 1 / 1 | pass |
| `pdf-properties` | pass, pass | none | 1 / 0 | pass |
| `pdf-protect` | pass, pass | none | 1 / 1 | pass |
| `pdf-number` | pass, pass | none | 3 / 1 | pass |
| `pdf-watermark` | pass, pass | none | 3 / 1 | pass |
| `pdf-sign` | pass, pass | none | 1 / 0 | pass |
| `pdf-fill` | pass, pass | none | 1 / 0 | pass |
| `pdf-redact` | pass, pass | none | 2 / 0 | pass |
| `pdf-header-footer` | pass, pass | none | 1 / 0 | pass |
| `pdf-image-watermark` | pass, pass | none | 1 / 0 | pass |
| `pdf-resize` | pass, pass | none | 1 / 0 | pass |
| `pdf-text` | pass, pass | none | 1 / 0 | pass |
| `pdf-crop` | pass, pass | none | 1 / 0 | pass |
| `pdf-target-size` | pass, pass | none | 1 / 0 | pass |
| `pdf-unlock` | pass, pass | none | 1 / 0 | pass |
| `document-convert` | pass, pass | none | 2 / 0 | pass |
| `document-merge` | pass, pass | xlsb, xls | 1 / 0 | pass |
| `ebook-convert` | pass, pass | none | 1 / 0 | pass |
| `office-media` | pass, pass | none | 1 / 0 | pass |
| `sheet-convert` | pass, pass | xlsb, xls | 2 / 0 | pass |
| `sheet-merge` | pass, pass | xlsb, xls | 1 / 0 | pass |
| `sheet-edit` | pass, pass | xlsb, xls | 6 / 0 | pass |
| `csv-merge` | pass, pass | none | 1 / 0 | pass |
| `csv-split` | pass, pass | none | 1 / 0 | pass |
| `csv-clean` | pass, pass | none | 1 / 0 | pass |
| `slides-convert` | pass, pass | none | 1 / 0 | pass |
| `data-convert` | pass, pass | none | 2 / 2 | pass |
| `data-format` | pass, pass | none | n/r | pass |
| `text-encoding` | pass, pass | none | 1 / 0 | pass |
| `base64` | pass, n/a | none | 1 / 0 | pass |
| `archive-create` | pass, n/a | none | 3 / 0 | pass |
| `archive-extract` | pass, pass | none | 2 / 0 | pass |
| `archive-test` | pass, pass | none | 1 / 0 | pass |
| `archive-convert` | pass, pass | none | 1 / 0 | pass |
| `audio-convert` | pass, pass | none | 16 / 0 | pass |
| `audio-merge` | pass, pass | none | 1 / 0 | pass |
| `audio-split` | pass, pass | none | 2 / 0 | pass |
| `audio-tags` | pass, pass | none | 1 / 0 | pass |
| `video-convert` | pass, pass | none | 18 / 2 | pass |
| `video-split` | pass, pass | none | 3 / 1 | pass |
| `video-merge` | pass, pass | none | 2 / 1 | pass |
| `video-gif-edit` | pass, pass | none | 1 / 0 | pass |
| `video-frames` | pass, pass | none | 2 / 1 | pass |
| `video-audio` | pass, pass | none | 2 / 0 | pass |
| `video-mute` | pass, pass | none | 2 / 0 | pass |
| `video-add-audio` | pass, pass | none | 1 / 0 | pass |
| `media-strip` | pass, pass | none | 1 / 0 | pass |
| `checksum` | pass, n/a | none | 1 / 0 | pass |
| `file-hashes` | pass, n/a | none | 1 / 0 | pass |
| `hash-verify` | pass, pass | sha256, sha512, sha1, md5 | 1 / 0 | pass |
| `duplicates` | pass, n/a | none | 1 / 0 | pass |
| `file-compare` | pass, n/a | none | 3 / 0 | pass |
| `batch-rename` | pass, n/a | none | 3 / 0 | pass |
| `file-report` | pass, n/a | none | 1 / 0 | pass |
| `file-split` | pass, n/a | none | 1 / 0 | pass |
| `qr-create` | pass, n/a | none | 1 / 0 | pass |
| `qr-read` | pass, pass | heic, heif | 1 / 0 | pass |
| `barcode-create` | pass, pass | none | 1 / 0 | pass |
| `barcode-read` | pass, pass | heic, heif | 1 / 0 | pass |
| `subtitle-convert` | pass, pass | none | 1 / 0 | pass |
| `subtitle-extract` | pass, pass | mp4, mov, m4v | 1 / 0 | pass |
| `subtitle-add` | pass, pass | none | 1 / 0 | pass |
| `pdf-repair` | pass, pass | none | 1 / 0 | pass |
| `file-join` | pass, n/a | none | 1 / 0 | pass |

## Unverified settings

- `video-convert` MP4 quality, video-bitrate, fps, mute, crop, rotate, start / end with installed FFmpeg: run with --ffmpeg PATH to an FFmpeg with an H.264 encoder
- `video-split / video-merge` MP4 split and merge with installed FFmpeg: run with --ffmpeg PATH to an FFmpeg with an H.264 encoder
- `video-convert / video-frames` H.264 and HEVC input (hvc1 and hev1) with installed FFmpeg: run with --ffmpeg PATH to an FFmpeg with an H.264 encoder
- `convert` jxl output read by libjxl: neither pillow-jxl-plugin nor djxl (libjxl) is installed

## Screens

`check-tool-screens.mjs` loaded all 87 tools at 1160×780, 760×800, 360×480 and 1440×900, light and dark, in Chromium, with no findings.
It checks script errors, accessibility rules, clipping, keyboard focus and the progress, failure and success states.
Native answers in that run are test doubles. A passing screen means it renders and behaves, not that its design was reviewed or redone.
The run began before the last two fixes (merge page count, sidebar version); the focused checks for those passed afterwards.

## Pages in 1.0.0-beta.1

| Page | This beta |
| --- | --- |
| Home | routing fixed; support note added; design otherwise as before |
| Opened files (chooser) | receives Home picks and drops; design unchanged |
| Tool workspaces | hidden-workspace layout bug, merge page count and small targets fixed; not redesigned |
| Settings | layout bug after visiting a tool fixed; not redesigned |
| About | support card added |
| All tools, categories, History, Search, dialogs | unchanged |

## Not verified

- Windows and Linux.
- A real window: Finder drag and drop, the native file chooser, "More tools" on the macOS wheel, system notifications, media playback.
