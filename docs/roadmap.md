# Roadmap

Filewirl is an offline desktop toolkit. What works today is recorded in the
[capability matrix](capability-matrix.md); this page lists what does not yet, counted against the
published release, 0.8.0: see its [notes](release-notes-0.8.0.md).

## Still open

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
- Editing a PDF's existing text, certificate-based signing and signature validation.
- Converting PDFs to spreadsheets or slides, and saving slides as pictures.
- Reading legacy `.doc` and `.ppt`, Keynote, Numbers and camera RAW files.
- Opening H.264 and HEVC on Linux through GStreamer or VA-API, without an
  installed FFmpeg. A quality, bitrate or target size for MP4 on a Mac without
  one. Tone mapping for HDR phone video, which is converted to 8-bit as it is.
- Burning subtitles into video, and editing animated WebP and APNG.
- ARM and Flatpak builds for Linux.

Suggestions are welcome in
[issues](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose).
