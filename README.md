<p align="center">
  <img src="assets/brand/filewirl-192.png" width="96" height="96" alt="Filewirl logo">
</p>

<h1 align="center">Filewirl</h1>

<p align="center"><b>All your file tools. Entirely offline.</b></p>

<p align="center">Convert, compress, edit and organise everyday files on macOS, Windows and Linux.<br>Free and open source. No uploads, accounts, subscriptions or plan-based quotas.</p>

<p align="center">
  <picture><img src="assets/badges/open-source.svg" height="24" alt="Open source"></picture>
  <picture><img src="assets/badges/license.svg" height="24" alt="Apache 2.0"></picture>
  <picture><img src="assets/badges/offline.svg" height="24" alt="Offline first"></picture>
  <picture><img src="assets/badges/release.svg" height="24" alt="Release 0.8.0"></picture>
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
  <img src="website/assets/shots/studio-home-light-1600.webp" alt="Filewirl Studio Home with tool search and file categories" width="92%">
</picture>

</p>
<p align="center"><sub>Studio, shown in an earlier published preview.</sub></p>

Filewirl is a desktop app with 87 tools for images, PDFs, Word and Excel files, slides, data, archives, audio and video. It converts HEIC to JPG, merges, signs and compresses PDFs, turns Word into PDF, CSV into Excel, video into GIF or MP3, and more, without sending a file anywhere. It is an offline alternative to online converters for anyone who would rather not upload private documents.

## Download

Filewirl 0.8.0 is available for all three systems: [download it from the website](https://filewirl.app/download), which picks the right file for your computer, or take a file straight from the [release](https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.8.0). Checksums are in `SHA256SUMS.txt` beside the files.

| System | Needs | File |
| --- | --- | --- |
| macOS | macOS 13 or later, Apple silicon or Intel | [Universal DMG](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.8.0/Filewirl-0.8.0-macos-universal.dmg) |
| Windows | 64-bit Windows 11 | [Installer](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.8.0/Filewirl.Studio_0.8.0_x64-setup.exe) |
| Linux | 64-bit x86 | [AppImage](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.8.0/Filewirl.Studio_0.8.0_amd64.AppImage), [DEB](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.8.0/Filewirl.Studio_0.8.0_amd64.deb), [RPM](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.8.0/Filewirl.Studio-0.8.0-1.x86_64.rpm) |

<details>
<summary>Terminal installation (checksum verified)</summary>

Or install from a terminal. Each command takes the same package and refuses it unless it matches the published checksum.

macOS (Terminal):

<!-- install:macos -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "46eaff0d335bffbe9fc0bd9381d5f7d57b15637f85d6244b8c409c351b0d3e01  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

Windows (PowerShell):

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-0.8.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.8.0/Filewirl.Studio_0.8.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "c96905867fc9d64fef2ab24aed3e8a437b81a1cf3725157aec5a32c4818cb551") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

Linux (x86-64):

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "46eaff0d335bffbe9fc0bd9381d5f7d57b15637f85d6244b8c409c351b0d3e01  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
```
<!-- /install -->

</details>

macOS: open the DMG and drag Filewirl into Applications. Windows: run the installer. Linux: choose the package for your distribution. The installers are not notarized or signed with a paid certificate, so your system may ask for approval the first time; [installation](docs/installation.md) explains why and how. Updates inside the app are verified against Filewirl's own signing key. Want to help test? See the [testing guide](docs/testing-guide.md).

## Why I built it

Working with your own files shouldn't require uploading them to a website, creating an account, paying a subscription or switching between a dozen applications.

I wanted one lightweight app that brings everyday file tools together, works entirely offline and leaves you in control. Filewirl is my attempt to make that simpler, more private and open to everyone.

**You shouldn't have to pay to work with your own files.**

## What it does

| | Everyday jobs |
| --- | --- |
| Images | Convert, compress to a size, resize, crop, watermark, redact, adjust colours, combine and split |
| PDFs | Merge, split, reorder, compress, sign, fill forms, redact, repair, protect and unlock, page numbers, headers, watermarks, images and text in or out |
| Documents | Word, OpenDocument, RTF, Markdown, HTML and EPUB conversion and merging |
| Presentations | PowerPoint and OpenDocument slides to PDF or text |
| Spreadsheets | Excel, ODS, CSV and TSV conversion, column edits, filtering, sorting, cleaning and splitting |
| Audio | Convert, trim, join, split, change speed or volume, even out loudness, edit tags |
| Video | Convert, trim, resize, join, extract sound or frames, add sound, convert and add subtitles, make GIFs |
| Archives | Create, browse, extract and test ZIP, 7Z and TAR |
| Data and text | JSON, YAML, TOML and XML conversion and formatting, text encodings |
| File utilities | Checksums, duplicates, compare, batch rename, split and join, QR codes and barcodes |

Audio and video formats depend on the build and the operating system. The [feature catalogue](https://filewirl.app/features) lists the tools, and the [capability matrix](docs/capability-matrix.md) says what has been verified.

## What makes Filewirl different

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

## Getting started

1. Install Filewirl and open Studio, or use Wirl.
2. Choose or drop your files.
3. Pick a tool, or describe the job in search, such as "heic to jpg".
4. Adjust settings if you need to.
5. Run it. The results are saved as new files.

## Privacy

Processing happens locally. There is no account, telemetry or tracking, and History stays on your computer. The one network request Filewirl can make is an update check to GitHub, which tells you when a new version is out; the welcome screen and Settings can turn it off. See [updates](docs/updates.md) and the [security policy](SECURITY.md).

## Architecture

<p align="center"><img src="assets/architecture-flow.svg" width="760" alt="You use Studio or Wirl, then a native bridge passes the work to the processing engine, which writes new files"></p>

Rust for the engine and command line, Svelte and TypeScript in Tauri for Studio, Swift for the macOS menu-bar app, and a minimal LGPL build of FFmpeg as a separate program for some media formats. More in [architecture](docs/architecture.md) and [media engine](assets/licenses/MEDIA-ENGINE.md).

Public builds ship the open-formats engine: it reads and writes WebM (VP9), MP3, Opus, FLAC and similar open formats and contains no H.264, HEVC or AAC decoder or encoder of its own. On macOS, Apple's converter handles those formats. Filewirl's own sound decoder also reads AAC (AAC-LC). The engine is a plain file, `filewirl-media`, next to the app; you may replace it with your own build of the same [sources](scripts/build-media-engine.sh). The [redistribution review](docs/media-redistribution-review.md) lists the licence duties and open patent questions.

## Questions and answers

### Is Filewirl free?

Yes. It is free and open source under the Apache-2.0 licence, with no paid tier, account, watermark or daily limit.

### Does Filewirl upload my files?

No. Every file is processed on your own computer, and the tools work with the network switched off. The only request the app can make is an optional update check to GitHub.

### How do I convert HEIC to JPG?

Open the photo in Filewirl, choose Convert images and pick JPEG. This works on macOS, and on Linux with the system's libheif. On Windows it uses Windows' own codec, which needs Microsoft's HEIF Image Extensions and HEVC Video Extensions.

### Can it merge, compress or password-protect PDFs offline?

Yes. Filewirl merges, splits, reorders, rotates, compresses, protects, unlocks, numbers and watermarks PDFs. It can also sign, fill forms in and redact PDFs; a signature is a picture or typed name, not a certificate. It does not edit a PDF's existing text.

### Which video formats work?

WebM and MKV with open codecs, and GIF, work on all three systems. On macOS, Apple's converter also handles MP4, MOV and M4V. H.264 and HEVC video, which most phones record, opens on Windows through Windows' own decoders or an installed FFmpeg (HEVC needs Microsoft's HEVC Video Extensions), and on Linux through an installed FFmpeg. See the [capability matrix](docs/capability-matrix.md).

### Does it have OCR or AI background removal?

No. Neither is built yet.

### Is it safe to install if my system warns me?

The installers are not notarized by Apple or signed with a Microsoft certificate, which is why the warning appears. Download from this repository's releases, compare the file with `SHA256SUMS.txt`, and follow [installation](docs/installation.md).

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

## What's new

See the [0.8.0 release notes](docs/release-notes-0.8.0.md) and the [changelog](CHANGELOG.md).

## Where it's going

Next: hands-on testing on Windows and Linux desktops, and signed packages. See the [roadmap](docs/roadmap.md), which also lists what is not built yet.

## License

Filewirl's own code is [Apache-2.0](LICENSE). Bundled projects, including FFmpeg and its codec libraries, keep their own licences: see the [third-party notices](THIRD_PARTY_NOTICES.md) and the [branding policy](assets/BRANDING.md).

## Creator

Created by [Rohit Kumar Pulamarasetty](https://github.com/RohitPulamarasetty) ([about](https://filewirl.app/about#creator)). If something breaks or feels awkward, please say so.

Filewirl is free, and nothing is locked. If it helps you, you can support it through [Buy Me a Coffee](https://www.buymeacoffee.com/rohitpulamarasetty) or [GitHub Sponsors](https://github.com/sponsors/RohitPulamarasetty/).
