## Filewirl 1.0.0

> **Status:** not published. This is the text of a draft release.

Filewirl for **macOS, Windows and Linux**: a free, offline set of everyday file tools (images, PDFs, documents, spreadsheets, archives, audio and video) with two ways in: **Studio**, the full app with 72 tools, and **Wirl**, a quick-action wheel for the files you have picked. Nothing is uploaded and there is no account.

The installers are not notarized by Apple or signed with a Microsoft certificate, because Filewirl does not pay for either. Your system may ask for approval on first launch (see the [install guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/installation.md)). Downloads are checked against `SHA256SUMS.txt`, carry a build-provenance record (`gh attestation verify <file> -R RohitPulamarasetty/filewirl`), and in-app updates are verified against Filewirl's own signing key.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-1.0.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_1.0.0_x64-setup.exe` | 64-bit Windows 11 (Windows 10 is untested) |
| Linux | `Filewirl.Studio_1.0.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; WebKitGTK 4.1 for the DEB and RPM (the AppImage bundles it) |

### What changed since 0.7.0

- Sliders in Studio sit beside an exact number box with a unit and a reset button, and do not move while you drag.
- Dropdown lists open in the right place in every engine, stay inside the window and close when their control scrolls away.
- Dragging a sidebar or panel handle no longer selects text; choosing a zoom while a preview is being made is no longer undone when the preview finishes.
- HEIC and HEIF open and save on Linux and Windows through the computer's own libheif (nothing is bundled): see the [capability matrix](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/capability-matrix.md) for what each distribution needs.
- Phone video (H.264 or HEVC, usually with AAC sound) opens on Windows and Linux through what the computer has; Windows also saves MP4, MOV, M4V, M4A and AAC with its own encoders, and Linux does with an installed FFmpeg that has an H.264 encoder.
- Every setting of every tool was measured against an independent reader (`docs/tool-settings-verification.md`); settings a tool does not read are refused instead of ignored.
- Clearer messages: a codec that cannot be opened is named, a missing output folder is named, a backwards PDF page range says what is wrong.
- Very deeply nested XML and very long unbroken text lines no longer stall or end a job.
- `pdf protect --allow-edit`, and `--colour` for `pdf number` and `pdf watermark`.
- filewirl.app: the site, its install commands and release downloads now live on the new domain; analytics are off until you accept.

### Known limitations

- Not notarized or signed with a paid certificate (see above).
- Windows and Linux are tested automatically on clean virtual machines: installing, clicking through the app windows, processing files, updating and uninstalling. No person has tried them on a physical desktop, so file-manager menus, drag and drop, notifications, the tray and multi-monitor placement need real-world reports (see the [testing guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md)).
- Linux: Ubuntu 22.04 and Fedora 42 images for the desktop app; Wayland and ARM are untested.
- HEIC on Linux and Windows needs libheif and an HEVC plugin on the computer; openSUSE can open HEIC with Packman's FFmpeg but cannot save it. Fedora needs RPM Fusion's libheif-freeworld.
- The media engine is the open-formats build and cannot itself read or write H.264, HEVC or AAC; macOS uses Apple's converter, Windows uses Media Foundation (HEVC needs Microsoft's HEVC extension) and Linux uses an installed FFmpeg.
- Converting a PDF carries over its text only, not its pictures or layout. Copying Hindi and some other Indic text out of a PDF that Filewirl made can repeat letters.
- Headers, footers, chart text and SmartArt in Word files are not converted; Word and PowerPoint previews are approximate; legacy `.doc` and `.ppt` files are not read.
- HDR video is converted without tone mapping. WAV, AIFF, CAF and AAC files hold no title or artist tags.
- No AI or OCR features.

### Licences and source

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL 2.1 or later), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD with patent grant). The exact sources, checksums and build script are attached as `media-engine-sources.tar.gz`; you may replace `filewirl-media` with your own build of the same sources. All notices are under Settings, About.

Found a problem? Use [Tester feedback](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=tester_feedback.yml) or [Bug report](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=bug_report.yml). Please do not attach private files.
