# Tool verification matrix

Version 0.4.1 with the unreleased audit changes, 10 December 2026. "Engine" is
a release build of `filewirl-engine` run by `scripts/sweep-all-tools.py`: all
72 tools passed on valid input and 61 of 61 damaged inputs were handled, with
originals unchanged. `scripts/test-settings.py` adds 36 checks that a setting
changes the output; it does not cover every setting or format. **Only
`convert` has been clicked through in Studio's real window** (two PNG images to
lossless WebP on macOS, version 0.2.0 preview). Nothing has been clicked through
on Windows or Linux. Windows and Linux run the same sweep in
`desktop-packages.yml`; read the latest run for their result.

| Tool | macOS engine, valid input | macOS engine, damaged input | Studio window |
| --- | --- | --- | --- |
| `convert` | pass | pass | pass (macOS) |
| `compress` | pass | pass | not verified |
| `resize` | pass | pass | not verified |
| `crop` | pass | pass | not verified |
| `rotate` | pass | pass | not verified |
| `adjust` | pass | pass | not verified |
| `enhance` | pass | pass | not verified |
| `watermark` | pass | pass | not verified |
| `canvas` | pass | pass | not verified |
| `metadata` | pass | pass | not verified |
| `redact` | pass | pass | not verified |
| `palette` | pass | pass | not verified |
| `icons` | pass | pass | not verified |
| `combine` | pass | pass | not verified |
| `split` | pass | pass | not verified |
| `images-pdf` | pass | pass | not verified |
| `animation` | pass | pass | not verified |
| `pdf-organize` | pass | pass | not verified |
| `pdf-merge` | pass | pass | not verified |
| `pdf-split` | pass | pass | not verified |
| `pdf-images` | pass | pass | not verified |
| `pdf-extract` | pass | pass | not verified |
| `pdf-rotate` | pass | pass | not verified |
| `pdf-compress` | pass | pass | not verified |
| `pdf-properties` | pass | pass | not verified |
| `pdf-protect` | pass | pass | not verified |
| `pdf-number` | pass | pass | not verified |
| `pdf-watermark` | pass | pass | not verified |
| `pdf-text` | pass | pass | not verified |
| `pdf-crop` | pass | pass | not verified |
| `pdf-unlock` | pass | pass | not verified |
| `document-convert` | pass | pass | not verified |
| `document-merge` | pass | pass | not verified |
| `ebook-convert` | pass | pass | not verified |
| `office-media` | pass | pass | not verified |
| `sheet-convert` | pass | pass | not verified |
| `sheet-merge` | pass | pass | not verified |
| `sheet-edit` | pass | pass | not verified |
| `csv-merge` | pass | pass | not verified |
| `csv-split` | pass | pass | not verified |
| `csv-clean` | pass | pass | not verified |
| `slides-convert` | pass | pass | not verified |
| `data-convert` | pass | pass | not verified |
| `data-format` | pass | pass | not verified |
| `text-encoding` | pass | pass | not verified |
| `base64` | pass | n/a | not verified |
| `archive-create` | pass | n/a | not verified |
| `archive-extract` | pass | pass | not verified |
| `archive-test` | pass | pass | not verified |
| `archive-convert` | pass | pass | not verified |
| `audio-convert` | pass | pass | not verified |
| `audio-merge` | pass | pass | not verified |
| `audio-split` | pass | pass | not verified |
| `audio-tags` | pass | pass | not verified |
| `video-convert` | pass | pass | not verified |
| `video-split` | pass | pass | not verified |
| `video-merge` | pass | pass | not verified |
| `video-gif-edit` | pass | pass | not verified |
| `video-frames` | pass | pass | not verified |
| `video-audio` | pass | pass | not verified |
| `video-mute` | pass | pass | not verified |
| `checksum` | pass | n/a | not verified |
| `file-hashes` | pass | n/a | not verified |
| `hash-verify` | pass | pass | not verified |
| `duplicates` | pass | n/a | not verified |
| `file-compare` | pass | n/a | not verified |
| `batch-rename` | pass | n/a | not verified |
| `file-report` | pass | n/a | not verified |
| `file-split` | pass | n/a | not verified |
| `qr-create` | pass | n/a | not verified |
| `qr-read` | pass | pass | not verified |
| `file-join` | pass | n/a | not verified |

## File tool settings

Traced from `FilesWorkspace.svelte` through the Tauri bridge (which passes
`FileToolOptions` through unchanged) to the engine, 8 December 2026, macOS.
Media rows used the media engine from the internal preview.3 build. **Output**
means a Rust test reads what was written. **UI contract** means
`check-file-settings.mjs` checks what Studio offers and sends, with the engine
faked. **Reading** means the code was read and nothing was run for that setting.
None of this was clicked through in Studio's window, or run on Windows or Linux.

| Tool | Setting | Status | Evidence |
| --- | --- | --- | --- |
| audio-convert (combine), audio-merge | start, end, fades, normalise | fixed: were ignored on a join; now hidden and refused | output, UI contract |
| audio tools to M4A/AAC | quality above what AAC allows (default on 22 kHz mono) | fixed: failed; now saves lower and says so | output (m4a, macOS) |
| audio tools to MP3 | bitrate above the sample rate's limit | fixed: lowered silently; now reported | output |
| audio tools to MP3/Opus | sample rate the encoder lacks | fixed: not offered, refused | output, UI contract |
| video-audio without a decoder or engine | volume, channels, rate, fades, normalise | fixed: macOS export ignored them; now refused | decision function only; export not run |
| video-frames | pictures per second above 30 | fixed: clamped silently; now blocks the run | UI contract |
| video-frames | 3000 picture limit | fixed: stopped silently; now reported | output |
| archive-create, archive-convert | "None" for TAR.BZ2 and TAR.XZ | fixed: compressed anyway; not offered, refused | output, UI contract |
| archive-create | compression level for ZIP, 7Z, TAR.GZ | honoured | output |
| video-convert (system encoder only) | ProRes kept after leaving MOV | fixed: now returns to 1080p | reading |
| sheet-edit, csv-clean, csv-split, data-format, text-encoding, base64, file-split, qr-create, archive-convert, video-frames | File name | fixed: ignored | output |
| office-media, hash-verify, file-join | File name | fixed: ignored | reading |
| all | File name hidden after adding files | fixed: still sent; now not sent | reading |
| csv-clean, csv-merge | Save as CSV/TSV with mixed inputs | fixed: followed the first file only | output, UI contract |
| sheet-edit | Match capitals also changed the row filter | fixed | output |
| qr-create | PNG size | fixed: 512 px wrote 495 px | output |
| batch-rename | negative Start at | fixed: became 0 silently | reading |
| batch-rename | start number, digits | honoured | output (preview) |
| data-convert | readable/compact, indent | honoured | output |
| sheet-convert | line endings | honoured | output |
| document-convert | page size | honoured | output |
| audio-convert, audio-split | trim, volume, channels, silence, speed, part length, tags | honoured | output (existing tests) |
| video-split, video-merge, video-convert | part length, join size, aspect and fit | honoured | output (existing tests) |
| video-gif-edit | width, speed, frame rate, colours | honoured | output (existing tests) |
| sheet-edit, spreadsheet readers | columns, sort, fill, formula protection, sheet, delimiter, encoding | honoured | output (existing tests) |
| archive tools, pdf-text, pdf-crop | password, entries, pages, margins | honoured | output (existing tests) |
| video-convert, video-merge | quality, bitrate, rotate, flip, crop, frame rate, mute | passed to the encoder | reading; existing tests cover only part |
| documents and slides | speaker notes | passed to the reader | reading |
| csv-merge, csv-split, sheet-convert | first row is a header | passed to the writer | reading |
| csv-clean | trim, duplicates, empty rows toggled off | passed to the cleaner | reading |
| duplicates, file-hashes | likeness, algorithm | passed to the engine | reading |
| qr-create | error correction | passed to the encoder | reading |
| all | Reset and switching tools | every setting is restored; typed QR text is kept as content | reading; UI contract for a few |
