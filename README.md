<p align="center">
  <img src="assets/brand/filewirl-192.png" width="96" height="96" alt="Filewirl logo">
</p>

<h1 align="center">Filewirl: free offline file converter for macOS, Windows and Linux</h1>

<p align="center"><b>All your file tools. Entirely offline.</b></p>

<p align="center">A free, open-source desktop app for converting, compressing, editing and organising everyday files<br>directly on your computer. No uploads, no accounts, no subscriptions, no usage limits.</p>

<p align="center">
  <picture><img src="assets/badges/open-source.svg" height="24" alt="Open source"></picture>
  <picture><img src="assets/badges/license.svg" height="24" alt="Apache 2.0"></picture>
  <picture><img src="assets/badges/offline.svg" height="24" alt="Offline first"></picture>
  <picture><img src="assets/badges/macos.svg" height="24" alt="macOS 13 or later"></picture>
  <picture><img src="assets/badges/windows.svg" height="24" alt="Windows 11"></picture>
  <picture><img src="assets/badges/linux.svg" height="24" alt="Linux x64"></picture>
  <picture><img src="assets/badges/release.svg" height="24" alt="Preview release 0.7.0"></picture>
</p>

<p align="center">
  <a href="https://filewirl.app/">Website</a> ·
  <a href="https://filewirl.app/download">Download</a> ·
  <a href="https://filewirl.app/features">Features</a> ·
  <a href="docs/development.md">Documentation</a> ·
  <a href="https://github.com/RohitPulamarasetty/filewirl/issues/new/choose">Report an issue</a>
</p>

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/studio-home-dark-1600.webp">
  <img src="website/assets/shots/studio-home-light-1600.webp" alt="Filewirl Studio Home with tool search and file categories" width="49%">
</picture>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/studio-editor-dark-1600.webp">
  <img src="website/assets/shots/studio-editor-light-1600.webp" alt="Filewirl Studio editing an image with a live preview and settings" width="49%">
</picture>
</p>

Filewirl is a desktop app with 72 tools for images, PDFs, Word and Excel files, slides, data, archives, audio and video. It converts HEIC to JPG on a Mac, merges and compresses PDFs, turns Word into PDF, CSV into Excel, video into GIF or MP3, and more, without sending a file anywhere. It is an offline alternative to online converters for anyone who would rather not upload private documents.

## Why I built it

Working with your own files shouldn't require uploading them to a website, creating an account, paying a subscription or switching between a dozen applications.

I wanted one lightweight app that brings everyday file tools together, works entirely offline and leaves you in control. Filewirl is my attempt to make that simpler, more private and open to everyone.

**You shouldn't have to pay to work with your own files.**

## What it does

| | Everyday jobs |
| --- | --- |
| Images | Convert, compress to a size, resize, crop, watermark, redact, adjust colours, combine and split |
| PDFs | Merge, split, reorder, compress, protect and unlock, page numbers, watermarks, images and text in or out |
| Documents | Word, OpenDocument, RTF, Markdown, HTML and EPUB conversion and merging |
| Presentations | PowerPoint and OpenDocument slides to PDF or text |
| Spreadsheets | Excel, ODS, CSV and TSV conversion, column edits, filtering, sorting, cleaning and splitting |
| Audio | Convert, trim, join, split, change speed or volume, edit tags |
| Video | Convert, trim, resize, join, extract sound or frames, make GIFs |
| Archives | Create, browse, extract and test ZIP, 7Z and TAR |
| Data and text | JSON, YAML, TOML and XML conversion and formatting, text encodings |
| File utilities | Checksums, duplicates, compare, batch rename, split and join, QR codes |

Audio and video formats depend on the build and the operating system. The [feature catalogue](https://filewirl.app/features) lists the tools, and the [capability matrix](docs/capability-matrix.md) says what has been verified.

## Why it's different

- Your files are processed on your computer and never uploaded.
- Originals are not changed and existing files are not overwritten; results are new copies.
- Simple settings first, with technical controls under Advanced.
- Previews before you commit, and batches where they make sense.
- Built to stay modest on older computers, with a resource-saver mode.

## Two ways to use it

**Studio** is the full workspace: choose files, preview, adjust settings, run batches and check the results.

**Wirl** is a wheel of quick actions for the files you picked, up to six positions. Up to five depend on what they are, and the last, More tools, opens Studio with the same files loaded. On macOS it lives in the menu bar and can open while you drag; on Windows and Linux it opens from file-manager menus and the launcher. Simple conversions run straight away, and anything that needs settings opens the right Studio tool with your files already loaded.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/wirl-dark.png">
    <img src="assets/screenshots/wirl-light.png" width="340" alt="Wirl, the quick-action wheel as it appears on Windows and Linux, offering WebP, Compress, PNG, Make PDF, Resize and More tools for a photo">
  </picture>
</p>
<p align="center"><sub>The Windows and Linux wheel, shown with a sample photo. Simple conversions run straight away; options such as Compress or Resize open Studio with your files already loaded.</sub></p>

## Download

Filewirl 0.7.0 is a preview for all three systems: [download it from the website](https://filewirl.app/download), which picks the right file for your computer, or take a file straight from the [release](https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.7.0). Checksums are in `SHA256SUMS.txt` beside the files.

| System | Needs | File |
| --- | --- | --- |
| macOS | macOS 13 or later, Apple silicon or Intel | [Universal DMG](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.7.0/Filewirl-0.7.0-macos-universal.dmg) |
| Windows | 64-bit Windows 11 | [Installer](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.7.0/Filewirl.Studio_0.7.0_x64-setup.exe) |
| Linux | 64-bit x86 | [AppImage](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.7.0/Filewirl.Studio_0.7.0_amd64.AppImage), [DEB](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.7.0/Filewirl.Studio_0.7.0_amd64.deb), [RPM](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.7.0/Filewirl.Studio-0.7.0-1.x86_64.rpm) |

Or install from a terminal. Each command takes the same package and refuses it unless it matches the published checksum.

macOS (Terminal):

<!-- install:macos -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "01d72d0e937c525f0354d7d50840e4e85cd2b8cb1a9e07a43d0f70f1e5617dd6  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

Windows (PowerShell):

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-0.7.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.7.0/Filewirl.Studio_0.7.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "a28ec7e4cc174e7a5365e95b1fe4e9edcd3032d04af7fe1da3f661b8a12af6e2") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

Linux (x86-64):

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "01d72d0e937c525f0354d7d50840e4e85cd2b8cb1a9e07a43d0f70f1e5617dd6  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
```
<!-- /install -->

macOS: open the DMG and drag Filewirl into Applications. Windows: run the installer. Linux: choose the package for your distribution. Preview builds are not notarized or signed with a paid certificate, so your system may ask for approval the first time; [installation](docs/installation.md) explains why and how. Updates inside the app are verified against Filewirl's own signing key. Want to help test? See the [testing guide](docs/testing-guide.md).

## Getting started

1. Install Filewirl and open Studio, or use Wirl.
2. Choose or drop your files.
3. Pick a tool, or describe the job in search, such as "heic to jpg".
4. Adjust settings if you need to.
5. Run it. The results are saved as new files.

## Privacy

Processing happens locally. There is no account, telemetry or tracking, and History stays on your computer. The one network request Filewirl can make is an update check to GitHub, which tells you when a new version is out; the welcome screen and Settings can turn it off. See [updates](docs/updates.md) and the [security policy](SECURITY.md).

## Under the hood

<p align="center"><img src="assets/architecture-flow.svg" width="760" alt="You use Studio or Wirl, then a native bridge passes the work to the processing engine, which writes new files"></p>

Rust for the engine and command line, Svelte and TypeScript in Tauri for Studio, Swift for the macOS menu-bar app, and a minimal LGPL build of FFmpeg as a separate program for some media formats. More in [architecture](docs/architecture.md) and [media engine](assets/licenses/MEDIA-ENGINE.md).

Public builds ship the open-formats engine: it reads and writes WebM (VP9), MP3, Opus, FLAC and similar open formats and contains no H.264, HEVC or AAC decoder or encoder of its own. For those, Filewirl uses what your computer already has and says so when it has nothing: Apple's converter on macOS, Windows Media Foundation on Windows, and an FFmpeg you have installed on any system. Filewirl's own sound decoder also reads AAC (AAC-LC). That engine is a plain file, `filewirl-media`, next to the app; you may replace it with your own build of the same [sources](scripts/build-media-engine.sh). The [redistribution review](docs/media-redistribution-review.md) lists the licence duties and open patent questions.

## Questions and answers

### Is Filewirl free?

Yes. It is free and open source under the Apache-2.0 licence, with no paid tier, account, watermark or daily limit.

### Does Filewirl upload my files?

No. Every file is processed on your own computer, and the tools work with the network switched off. The only request the app can make is an optional update check to GitHub.

### How do I convert HEIC to JPG?

On macOS, open the photo in Filewirl, choose Convert images and pick JPEG. On Linux the same works when the system `libheif` and its HEVC plugin are installed (for example `libheif1`, `libheif-plugin-libde265` and `libheif-plugin-x265` on Ubuntu); Fedora needs `libheif-freeworld` from RPM Fusion; on openSUSE, reading works with Packman's FFmpeg libraries but no packaged HEVC encoder exists to save HEIC. Filewirl loads these at run time and bundles nothing. On Windows, HEIC works only if you place a `libheif.dll` (with its HEVC codecs) beside `filewirl.exe`; otherwise Filewirl says the codec is missing.

### Can it merge, compress or password-protect PDFs offline?

Yes. Filewirl merges, splits, reorders, rotates, compresses, protects, unlocks, numbers and watermarks PDFs. It does not edit the text of a PDF or sign it.

### Which video formats work?

WebM, MKV and GIF work on all three systems with open codecs. On macOS, Apple's converter also handles MP4, MOV and M4V. Filewirl 0.7.0 cannot open H.264 or HEVC video on Windows or Linux. After 0.7.0 (not yet released), Windows opens H.264 and HEVC with its own Media Foundation decoders (HEVC needs Microsoft's HEVC Video Extensions) and saves MP4, MOV and M4V with Windows' H.264 and AAC encoders, and any system uses an FFmpeg you have installed, for example `sudo apt install ffmpeg`. Settings, under Advanced, lists what your computer can do with H.264, HEVC and AAC. These new routes are tested by the project's continuous integration; see the [capability matrix](docs/capability-matrix.md) for what has been checked where.

### Does it have OCR or AI background removal?

No. Neither is built yet.

### Is it safe to install if my system warns me?

Preview builds are not notarized by Apple or signed with a Microsoft certificate, which is why the warning appears. Download from this repository's releases, compare the file with `SHA256SUMS.txt`, and follow [installation](docs/installation.md).

## Build from source

You need the Rust toolchain in `rust-toolchain.toml`. Studio also needs Node.js 22.12 or newer and, on Windows and Linux, the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/RohitPulamarasetty/filewirl.git
cd filewirl
cargo build --release -p filewirl-cli
cargo test --workspace --locked
```

On macOS, build the whole app into a new folder outside the checkout:

```sh
scripts/build-desktop-macos.sh ../filewirl-build
```

The [development guide](docs/development.md) covers the rest.

## Contributing

Bug reports, ideas, code, documentation, accessibility, performance and testing on real Windows and Linux machines are all welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md).

## Where it's going

0.7.0 builds on the full review of every tool: your data, documents, photos and audio keep what they held, and Filewirl appears under Open With. A stable 1.0 follows once Windows and Linux have had real-world testing and the packages are signed. See the [roadmap](docs/roadmap.md), which also lists what is not built yet.

## License

Filewirl's own code is [Apache-2.0](LICENSE). Bundled projects, including FFmpeg and its codec libraries, keep their own licences: see the [third-party notices](THIRD_PARTY_NOTICES.md) and the [branding policy](assets/BRANDING.md).

## Creator

Created by [Rohit Kumar Pulamarasetty](https://github.com/RohitPulamarasetty) ([about](https://filewirl.app/about#creator)). If something breaks or feels awkward, please say so.
