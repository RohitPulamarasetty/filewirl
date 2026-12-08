# Tool verification matrix

Version 0.2.0, 8 December 2026. "Engine" is the packaged `filewirl-engine`
run by `scripts/sweep-all-tools.py`: one representative setting per tool, with
outputs checked by independent libraries. It does not cover every setting or
format. **Only `convert` has been clicked through in Studio's real
window**: two PNG images to lossless WebP on macOS (preview.2). That run found
a batch hang, since fixed, which the engine sweep cannot see. Nothing has been
clicked through on Windows or Linux. Windows and Linux run the same sweep in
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
