<p align="center">
  <img src="assets/brand/filewirl-192.png" width="96" height="96" alt="Filewirl logo">
</p>

<h1 align="center">Filewirl</h1>

<p align="center"><b>All your file tools. Entirely offline.</b></p>

<p align="center">A free, open-source desktop app for converting, compressing, editing and organising everyday files<br>directly on your computer. No uploads, no accounts, no subscriptions, no usage limits.</p>

<p align="center">
  <picture><img src="assets/badges/open-source.svg" height="24" alt="Open source"></picture>
  <picture><img src="assets/badges/license.svg" height="24" alt="Apache 2.0"></picture>
  <picture><img src="assets/badges/offline.svg" height="24" alt="Offline first"></picture>
  <picture><img src="assets/badges/macos.svg" height="24" alt="macOS 13 or later"></picture>
  <picture><img src="assets/badges/windows.svg" height="24" alt="Windows 11"></picture>
  <picture><img src="assets/badges/linux.svg" height="24" alt="Linux x64"></picture>
  <picture><img src="assets/badges/release.svg" height="24" alt="Preview release 0.3.0"></picture>
</p>

<p align="center">
  <a href="https://filewirl.vercel.app/">Website</a> ·
  <a href="https://filewirl.vercel.app/download">Download</a> ·
  <a href="https://filewirl.vercel.app/features">Features</a> ·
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

Audio and video formats depend on the build and the operating system. The [feature catalogue](https://filewirl.vercel.app/features) lists the tools, and the [capability matrix](docs/capability-matrix.md) says what has been verified.

## Why it's different

- Your files are processed on your computer and never uploaded.
- Originals are not changed and existing files are not overwritten; results are new copies.
- Simple settings first, with technical controls under Advanced.
- Previews before you commit, and batches where they make sense.
- Built to stay modest on older computers, with a resource-saver mode.

## Two ways to use it

**Studio** is the full workspace: choose files, preview, adjust settings, run batches and check the results.

**Wirl** is a six-position wheel of quick actions for the files you picked. Five positions depend on what they are, and the sixth, More tools, opens Studio with the same files loaded. On macOS it lives in the menu bar and can open while you drag; on Windows and Linux it opens from file-manager menus and the launcher. Simple conversions run straight away, and anything that needs settings opens the right Studio tool with your files already loaded.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/wirl-dark.png">
    <img src="assets/screenshots/wirl-light.png" width="340" alt="Wirl, the six-position quick-action wheel as it appears on Windows and Linux, offering WebP, Compress, PNG, Make PDF, Resize and More tools for a photo">
  </picture>
</p>
<p align="center"><sub>The Windows and Linux wheel, shown with a sample photo. Simple conversions run straight away; options such as Compress or Resize open Studio with your files already loaded.</sub></p>

## Download

Filewirl 0.3.0 is a preview for all three systems: [download it from the website](https://filewirl.vercel.app/download), which picks the right file for your computer, or take a file straight from the [release](https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.3.0). Checksums are in `SHA256SUMS.txt` beside the files.

| System | Needs | File |
| --- | --- | --- |
| macOS | macOS 13 or later, Apple silicon or Intel | [Universal DMG](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.3.0/Filewirl-0.3.0-macos-universal.dmg) |
| Windows | 64-bit Windows 11 | [Installer](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.3.0/Filewirl.Studio_0.3.0_x64-setup.exe) |
| Linux | 64-bit x86 | [AppImage](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.3.0/Filewirl.Studio_0.3.0_amd64.AppImage), [DEB](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.3.0/Filewirl.Studio_0.3.0_amd64.deb), [RPM](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.3.0/Filewirl.Studio-0.3.0-1.x86_64.rpm) |

On a Mac, the easiest way is one command in Terminal, which installs Filewirl with no warning: `curl -fsSL https://filewirl.vercel.app/install.sh | sh` (it checks the download against the published checksum; [read the script](website/install.sh) first if you like). The installers are not signed with a paid Apple or Microsoft certificate, so a DMG or installer downloaded in a browser asks for approval on first launch: on macOS the first launch says it cannot verify the app, so choose Done, then open System Settings, Privacy & Security and choose Open Anyway (macOS 14 or earlier: Control-click the app and choose Open); on Windows choose More info, then Run anyway. Updates inside the app are verified against Filewirl's own signing key. Want to help test? See the [testing guide](docs/testing-guide.md).

## Getting started

1. Install Filewirl and open Studio, or use Wirl.
2. Choose or drop your files.
3. Pick a tool, or describe the job in search, such as "heic to jpg".
4. Adjust settings if you need to.
5. Run it. The results are saved as new files.

## Privacy

Processing happens locally. There is no account, telemetry or tracking, and History stays on your computer. The one network request Filewirl can make is an update check to GitHub, which is off until you turn it on or ask for it. See [updates](docs/updates.md) and the [security policy](SECURITY.md).

## Under the hood

<p align="center"><img src="assets/architecture-flow.svg" width="760" alt="You use Studio or Wirl, then a native bridge passes the work to the processing engine, which writes new files"></p>

Rust for the engine and command line, Svelte and TypeScript in Tauri for Studio, Swift for the macOS menu-bar app, and a minimal LGPL build of FFmpeg as a separate program for some media formats. More in [architecture](docs/architecture.md) and [media engine](assets/licenses/MEDIA-ENGINE.md).

Public builds ship the open-formats engine: it reads and writes WebM (VP9), MP3, Opus, FLAC and similar open formats and cannot read H.264 or AAC video. That engine is a plain file, `filewirl-media`, next to the app; you may replace it with your own build of the same [sources](scripts/build-media-engine.sh). The [redistribution review](docs/media-redistribution-review.md) lists the licence duties and open patent questions.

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

0.3.0 is the first preview for macOS, Windows and Linux. The next release, 0.3.1, will fix what testers find and exercise the signed in-app updater against a real earlier release; a stable 1.0 follows once Windows and Linux have had real-world testing. See the [roadmap](docs/roadmap.md) and [known gaps](docs/feature-gaps.md).

## License

Filewirl's own code is [Apache-2.0](LICENSE). Bundled projects, including FFmpeg and its codec libraries, keep their own licences: see the [third-party notices](THIRD_PARTY_NOTICES.md) and the [branding policy](assets/BRANDING.md).

## Creator

Created by [Rohit Kumar Pulamarasetty](https://github.com/RohitPulamarasetty) ([about](https://filewirl.vercel.app/about#creator)). If something breaks or feels awkward, please say so.
