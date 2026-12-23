## Filewirl 0.8.0

> **Status:** not published.

Filewirl for **macOS, Windows and Linux**: free, offline tools for images, PDFs, documents, spreadsheets, archives, audio and video. **Studio** is the full app, now with 87 tools (0.7.0 had 72); **Wirl** is a quick-action wheel for the files you have picked. Nothing is uploaded and there is no account.

### New since 0.7.0

**15 new tools**

- PDF: **Sign and add to PDF** (a visual signature, not a certificate one), **Fill PDF form**, **Redact PDF** (marked pages become pictures), **Headers and footers**, **Image watermark on PDF**, **Resize PDF pages**, **Compress PDF to a size**, **Repair PDF**.
- Video and audio: **Add audio to video**, **Remove media metadata**, **Convert subtitles**, **Extract subtitles**, **Add subtitles to video**.
- Barcodes: **Make barcodes** and **Read barcodes**.

**More you can do**

- HEIC and HEIF open and save on Linux through the system's libheif. On Windows they use Windows' own codec, which needs Microsoft's HEIF Image Extensions and HEVC Video Extensions.
- H.264 and HEVC phone video opens in every video tool. macOS and Windows open it themselves (HEVC on Windows needs Microsoft's extension); Linux uses an installed FFmpeg. On a Mac, MP4 can now be cropped, turned, sped up, muted and joined without FFmpeg. Windows also saves MP4, MOV, M4V, M4A and AAC; Linux does with an installed FFmpeg that can.
- Convert video can save HEVC, and ProRes in MOV, wherever the computer has an encoder for them. It tries the encoder before offering it. CAF sound is saved on every system.
- Target sizes for AVIF, loudness normalisation, video speed, and folder totals in File information.
- Merging, splitting and extracting PDF pages keep bookmarks, form fields, tags and links.
- Command line: `pdf protect --allow-edit`, and `--colour` for page numbers and watermarks.

**Better and fixed**

- A redesigned Studio: Home shows what you did last and opens files or whole folders, and every tool shares one layout with the preview, settings and files in the same places, in light and dark.
- Dropping different kinds of files together says where each one went.
- A default output folder, and Settings can clear temporary files, copy diagnostics and reset.
- Wirl offers actions for subtitle files, split parts and damaged PDFs.
- One consistent set of controls on every settings screen, with exact number boxes beside sliders.
- Dropdowns, panel dragging and preview zoom behave properly.
- Settings a tool cannot use are refused instead of ignored; error messages say what is wrong.
- Deeply nested XML or JSON and very long text lines no longer stall a job; converting archives has a size limit; sparse files in TAR archives are kept.
- The website and downloads are at filewirl.app.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-0.8.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_0.8.0_x64-setup.exe` | 64-bit Windows 11 (Windows 10 is untested) |
| Linux | `Filewirl.Studio_0.8.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; the DEB and RPM need WebKitGTK 4.1 |

<!-- signing -->The signing status of each installer is written here when it is built.<!-- /signing --> Check downloads against `SHA256SUMS.txt` or with `gh attestation verify <file> -R RohitPulamarasetty/filewirl`. In-app updates are verified against Filewirl's own signing key.

### Known limitations

- Redaction removes marked areas only; check the saved file. A visual signature does not prove who signed.
- PDF repair cannot bring back lost data. Barcode reading needs a sharp, straight picture. Picture subtitles cannot be turned into text.
- macOS is tested by hand on Apple silicon; the Intel half is built and checked automatically, not run on an Intel Mac by hand.
- Windows and Linux are tested by automated checks on virtual machines, not by hand on physical desktops ([testing guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md)). Wayland and ARM Linux are untested.
- HEIC on Linux needs libheif and an HEVC plugin, and on Windows Microsoft's HEIF Image Extensions and HEVC Video Extensions. Video formats also depend on the computer: HEVC on Windows needs Microsoft's extension, Linux uses an installed FFmpeg, and ProRes outside a Mac needs an installed FFmpeg. On a Mac without FFmpeg, MP4 has size presets but no quality, bitrate or target size. HDR video is saved as standard 8-bit without tone mapping. AVIF works everywhere and is as small as HEIC.
- Wirl on macOS suggests only some of the new tools; the rest are in Studio.
- Converting from PDF carries over text only. Word and PowerPoint previews are approximate; `.doc` and `.ppt` are not read.
- Spreadsheets past 20 million cells or 256 MB of text are refused.
- No AI or OCR.

### Licences and source

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL 2.1 or later), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD with patent grant). Its sources and build script are attached as `media-engine-sources.tar.gz`. All notices are under Settings, About.

Found a problem? [Report it](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose). Please do not attach private files.
