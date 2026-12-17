# Roadmap

Filewirl is an offline desktop toolkit. What works today is recorded in the
[capability matrix](capability-matrix.md); this page lists what does not yet, counted against the
published release. Some items already exist in unreleased source: see the
[1.0.0](release-notes-1.0.0.md) and [1.1.0](release-notes-1.1.0.md) notes.

## Before 1.0

- Hands-on testing on real Windows and Linux desktops: the tray, Wirl's
  file-manager menus, drag and drop, notifications and multiple monitors.
- Signed and notarized installers (see [signing](signing.md)).
- A patent and licensing decision on H.264, HEVC and AAC
  ([media review](media-redistribution-review.md)). Windows and Linux now reach
  them only through the system or an installed FFmpeg, and that decision covers
  the AAC decoder in Filewirl's own sound pipeline.

## Not built yet

- Text recognition (OCR) for scans and pictures.
- Background removal and upscaling.
- Editing or signing PDF content, and permanent PDF redaction.
- Converting PDFs to spreadsheets or slides, and saving slides as pictures.
- Reading legacy `.doc` and `.ppt`, Keynote, Numbers and camera RAW files.
- HEIC and HEIF on Windows and Linux.
- Opening H.264 and HEVC in the split, join and frame tools on a Mac without an
  installed FFmpeg (through AVFoundation), and on Linux through GStreamer or
  VA-API. Saving HEVC outside macOS. Tone mapping for HDR phone video, which is
  converted to 8-bit as it is.
- Burning subtitles into video, and editing animated WebP and APNG.
- Barcodes other than QR codes.
- ARM and Flatpak builds for Linux.

Suggestions are welcome in
[issues](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose).
