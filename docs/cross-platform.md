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

## macOS-only today

| Capability | macOS implementation | Windows route | Linux route |
| --- | --- | --- | --- |
| FLAC output | `afconvert` | Pure-Rust FLAC encoder in the engine (preferred on every platform) | Same |
| AAC / M4A / ALAC / AIFF / CAF output | `afconvert` | Media Foundation AAC encoder (built in) through the `windows` crate | GStreamer from the distribution when its AAC plugin is installed; otherwise only WAV and FLAC are offered |
| Video re-encode, resize, compress, trim | `avconvert` presets | Media Foundation transcode (H.264/HEVC where the system codec is installed) | GStreamer from the distribution, detected at run time; the tool is reported unavailable when the plugins are missing |
| HEIC/HEIF decode and encode | ImageIO | WIC with the HEIF/HEVC extensions | System libheif |
| Wirl (quick actions, drop target) | Menu-bar app, Finder Service | Tray app, Explorer context menu (IExplorerCommand) | Tray (StatusNotifierItem), file-manager actions (Nautilus/Dolphin) |
| Installer and updates | Staged app installer; signed in-app updates ([updates](updates.md)) | Signed NSIS installer; in-app updates run it ([updates](updates.md)) | AppImage updates itself; deb and rpm are left to the package manager |

Rules that hold on every platform:

- Every system or bundled encoder runs in the worker process on a private
  staging file, with a cleared environment. Its output is decoded again and
  checked (duration, tracks, readable data) before the exclusive no-clobber
  commit. A tool whose encoder is missing is reported unavailable through the
  `capabilities` output (`system_media`), never offered and then failed.
- No telemetry. History and activity stay local.
- No codec with unclear redistribution terms is bundled. Patent-encumbered
  codecs (HEVC, AAC on Linux) come from the operating system or are left out.

## Order of work

1. CI builds and runs the engine test suite on Windows and Linux. Platform
   differences found there (paths, file locking, no-clobber semantics) are
   fixed in the engine first.
2. A pure-Rust FLAC encoder, so lossless audio output no longer depends on
   macOS. WAV and FLAC then cover every platform.
3. Studio builds for Windows and Linux with the system webview; native file
   choosers and drag and drop are accepted by hand on each platform.
4. Media Foundation audio and video on Windows; GStreamer detection on Linux.
5. HEIC through WIC and libheif.
6. Wirl tray apps and file-manager integration, then signed installers.

Each step updates the [capability matrix](capability-matrix.md) and the
website catalogue only after it passes on that platform.

## Package build status (7 December 2026)

`.github/workflows/desktop-packages.yml` (manual or on changes to the workflow and Tauri config) builds unsigned internal packages from the shared Studio app, with the engine as a sidecar next to the executable.

| Platform | Package | Size in artifact | Verified in CI |
| --- | --- | --- | --- |
| Windows x64 | NSIS per-user installer, embedded WebView2 bootstrapper | 16 MB | Silent install, engine `--version`, Studio stays running 15 s, silent uninstall removes it |
| Linux x64 (Ubuntu 22.04 build) | AppImage, deb, rpm | deb 21.5 MB, rpm 21.5 MB, AppImage 98 MB (it bundles WebKitGTK). The first artifact also held 36 MB of packaging tools by mistake | deb install, engine `--version`, Studio stays running 20 s under Xvfb, remove |

Not verified: any real workflow (adding files, processing, drag-and-drop), Wayland, GNOME/KDE, ARM64, Windows 10, high-DPI, long and Unicode paths, notifications. In-app updates are exercised on CI with test keys only ([updates](updates.md)); no Windows or Linux update is published yet. Video and lossy audio output still depend on macOS tools.
