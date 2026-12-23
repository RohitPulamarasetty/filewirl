# Cross-platform plan

Filewirl ships first on macOS. This plan records what already runs on every
platform, what depends on macOS today, and the route to Windows and Linux.
Nothing here is released on Windows or Linux until it passes the same output,
cancellation and original-preservation checks on that platform.

## Already portable

The engine (`crates/core`) and CLI are plain Rust with pinned dependencies and
no platform UI. They build for Windows and Linux from source, and these tools
use no system codec:

- Images: decoding and encoding of JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG,
  AVIF, JPEG XL and JPEG 2000, and every image edit.
- PDFs: creation from images, merging, splitting, page operations, protection
  and the other `lopdf`/`hayro` routes.
- Documents, e-books and slides: reading DOCX, ODT, RTF, Markdown, HTML, text,
  EPUB, PPTX and ODP, and writing PDF (standard fonts), DOCX, ODT, HTML,
  Markdown, text and RTF.
- Spreadsheets: reading Excel, ODS, CSV, TSV and JSON tables (calamine) and
  writing XLSX (rust_xlsxwriter), CSV, TSV, JSON, HTML, Markdown and PDF.
- Data and text: JSON, JSON Lines, YAML, TOML, XML, CSV and TSV; encodings;
  Base64.
- Archives: ZIP, TAR, TAR.GZ and GZ, with the same hostile-archive limits.
- Audio: decoding of MP3, AAC, ALAC, FLAC, Vorbis, WAV, AIFF, CAF and the audio
  in MP4, MOV, MKV and WebM (symphonia), all processing (trim, join, gain,
  normalise, fades, channels, resampling) and WAV output.

The Studio app is Tauri 2 with a Svelte front end, so its interface runs on
WebView2 (Windows) and WebKitGTK (Linux) without changes to the UI code.

## How each system differs

The open-formats media engine (`filewirl-media`) ships in every public build and adds MP3, Opus and WebM (VP9) on all three systems; the routes below are what each system adds or falls back to.

| Capability | macOS implementation | Windows route | Linux route |
| --- | --- | --- | --- |
| FLAC output | `afconvert` | Pure-Rust FLAC encoder in the engine (preferred on every platform) | Same |
| AAC / M4A / AAC (ADTS) output | `afconvert` | Media Foundation AAC encoder, through the bundled engine's `aac_mf` wrapper | An FFmpeg the person installed; otherwise only WAV, FLAC, MP3, Opus, ALAC and AIFF |
| ALAC / AIFF output | `afconvert` | Bundled engine | Bundled engine |
| CAF output | `afconvert` | Bundled engine | Bundled engine |
| H.264 / HEVC video: open (convert, split, join, frames) | AVFoundation decodes (`crates/core/src/avf.rs`); the bundled engine does the rest, and `avconvert` saves MP4, MOV and M4V | Media Foundation decodes (HEVC needs Microsoft's HEVC Video Extensions); the bundled engine does the rest. An installed FFmpeg if Windows has no decoder | An installed FFmpeg. GStreamer and VA-API are not used |
| H.264 video: save (MP4, MOV, M4V) | `avconvert` presets (VideoToolbox) | Media Foundation, through the bundled engine's `h264_mf` | An installed FFmpeg with `libx264` or `libopenh264`; the tool lists MP4 only when it is there |
| HEVC video: save (Convert video) | `avconvert` presets | Windows' encoder, its own or the graphics chip's, through the bundled engine's `hevc_mf`; offered only after it has encoded a short test. An installed FFmpeg with `libx265` otherwise | An installed FFmpeg with `libx265` |
| ProRes video: save (Convert video, MOV) | `avconvert` preset | An installed FFmpeg | An installed FFmpeg |
| HEIC/HEIF decode and encode | ImageIO | Windows Imaging Component with Microsoft's HEIF and HEVC extensions | System libheif with its HEVC plugins |
| Wirl (quick actions) | Menu-bar app, Finder Service | Radial window from the Explorer menu and Send to ([unverified](wirl-platforms.md)) | Radial window from Dolphin and Nautilus ([unverified](wirl-platforms.md)) |
| Installer and updates | Staged app installer; signed in-app updates ([updates](updates.md)) | Signed NSIS installer; in-app updates run it ([updates](updates.md)) | AppImage updates itself; deb and rpm are left to the package manager |

Rules that hold on every platform:

- Every system or bundled encoder runs in the worker process on a private
  staging file, with a cleared environment. Its output is decoded again and
  checked (duration, tracks, readable data) before the exclusive no-clobber
  commit. A tool whose encoder is missing is reported unavailable through the
  `capabilities` output (`system_media`), never offered and then failed.
- No telemetry. History and activity stay local.
- No codec with unclear redistribution terms is bundled. Patent-encumbered
  codecs (H.264, HEVC, and AAC encoders) come from the operating system, or from
  an FFmpeg the person installed, or are left out. Filewirl's own AAC-LC sound
  decoder is the one exception, and its patent status is an open owner decision
  ([media review](media-redistribution-review.md)).

## Order of work

1. CI builds and runs the engine test suite on Windows and Linux. Platform
   differences found there (paths, file locking, no-clobber semantics) are
   fixed in the engine first.
2. A pure-Rust FLAC encoder, so lossless audio output no longer depends on
   macOS. WAV and FLAC then cover every platform.
3. Studio builds for Windows and Linux with the system webview; native file
   choosers and drag and drop are accepted by hand on each platform.
4. Media Foundation decoding and encoding on Windows (done for H.264, HEVC and
   AAC); an installed FFmpeg on Linux (done); GStreamer detection (not done).
5. HEIC through WIC and libheif (done).
6. Wirl tray apps and file-manager integration, then signed installers.

Each step updates the [capability matrix](capability-matrix.md) and the
website catalogue only after it passes on that platform.

## Package build status (7 December 2026)

`.github/workflows/desktop-packages.yml` (manual or on changes to the workflow and Tauri config) builds unsigned internal packages from the shared Studio app, with the engine as a sidecar next to the executable.

| Platform | Package | Size in artifact | Verified in CI |
| --- | --- | --- | --- |
| Windows x64 | NSIS per-user installer, embedded WebView2 bootstrapper | 16 MB | Silent install, engine `--version`, Studio stays running 15 s, silent uninstall removes it |
| Linux x64 (Ubuntu 22.04 build) | AppImage, deb, rpm | deb 21.5 MB, rpm 21.5 MB, AppImage 98 MB (it bundles WebKitGTK). The first artifact also held 36 MB of packaging tools by mistake | deb install, engine `--version`, Studio stays running 20 s under Xvfb, remove |

### Processing through the installed binaries

`scripts/test-installed-app.py` runs the installed `filewirl-engine` and its media engine from the command line and through the worker protocol Studio uses. Outputs are checked with Pillow, pypdf, openpyxl, PyAV, py7zr, `zipfile` and `tarfile`, which are installed for the test only.

It covers image conversion and compression; PDF merge, split, rotate and creation from images; spreadsheet and document conversion; ZIP, 7Z and TAR.GZ creation and extraction, including a path-escaping entry; MP3 and lossless FLAC; video conversion, compression, GIF, thumbnail, frames, sound and mute; batches with a bad file; Unicode names, spaces and punctuation; paths over 300 characters; existing files and folders that must not be replaced; cancellation (no output, staging file or media process left); and unchanged originals by SHA-256.

| Platform | Binaries tested | Result on 7 December 2026 |
| --- | --- | --- |
| Windows (GitHub `windows-latest`) | NSIS installation | 14 of 14 checks, including that Studio is built as a windowed program |
| Linux x64 (Ubuntu 22.04) | deb installation; engine from the extracted AppImage | 13 of 13 checks each |
| Linux x64 (Fedora 42 container) | rpm installation | 13 of 13 checks |
| macOS (local, Apple silicon) | Debug engine beside a locally built media engine, not an installed app | 13 of 13 checks |

Problems it found, now fixed: converting to XLSX failed for long file names containing emoji; on Linux, a short video encoded at a chosen bitrate could run at several times that rate.

Fixed after reading the Windows code paths: Studio's Cancel killed the worker, which would leave the media engine running and staging files behind; Studio and each job would open console windows; and "show in folder" passed Explorer a `\\?\` path. The script exercises the new cancellation mechanism the way Studio calls it. Clicking Cancel, the absence of console windows and the Explorer behaviour have not been observed on a Windows desktop.

Not verified: anything done in Studio's window. **Native file choosers and drag and drop are not exercised** on any platform: the system dialogs and an OS drag cannot be driven by this script, and the launch smoke test does not interact with the window. These need a person on each platform. Also unverified: Wayland, GNOME/KDE, ARM64, Windows 10, high-DPI, network drives and notifications. In-app updates are exercised on CI with test keys only ([updates](updates.md)); no Windows or Linux update is published yet.
