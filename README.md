<p align="center">
  <img src="assets/brand/filewirl-192.png" width="96" height="96" alt="Filewirl logo">
</p>

<h1 align="center">Filewirl</h1>

<p align="center">Offline file tools for macOS, Windows and Linux.</p>

<p align="center">
  <a href="https://github.com/RohitPulamarasetty/filewirl/releases"><img src="assets/badges/release.svg" height="20" alt="Release 0.9.0"></a>
  <a href="https://github.com/RohitPulamarasetty/filewirl/actions/workflows/core.yml"><img src="https://github.com/RohitPulamarasetty/filewirl/actions/workflows/core.yml/badge.svg?branch=main" height="20" alt="Engine tests"></a>
  <a href="LICENSE"><img src="assets/badges/license.svg" height="20" alt="Apache 2.0"></a>
</p>

<p align="center">
  <a href="https://filewirl.app/">Website</a> ·
  <a href="https://filewirl.app/download">Download</a> ·
  <a href="docs/capability-matrix.md">Formats</a> ·
  <a href="docs/development.md">Building</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/studio-home-dark-1600.webp">
  <img src="website/assets/shots/studio-home-light-1600.webp" alt="Filewirl Studio Home with tool search, a drop area and the most used tools" width="92%">
</picture>
</p>

Filewirl is a desktop app with 89 tools for images, PDFs, documents, spreadsheets, archives, audio and video. Everything runs on your own computer. There is no upload, no account and no paid tier.

Converting a photo or merging two PDFs shouldn't mean handing a private file to a website, or installing a different program for each job.

## Install

Filewirl 0.9.0 is available for macOS, Windows and Linux.

| System | Needs | File |
| --- | --- | --- |
| macOS | macOS 13 or later, Apple silicon or Intel | [Universal DMG](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.9.0/Filewirl-0.9.0-macos-universal.dmg) |
| Windows | 64-bit Windows 11 | [Installer](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.9.0/Filewirl.Studio_0.9.0_x64-setup.exe) |
| Linux | 64-bit x86 | [AppImage](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.9.0/Filewirl.Studio_0.9.0_amd64.AppImage), [DEB](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.9.0/Filewirl.Studio_0.9.0_amd64.deb), [RPM](https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.9.0/Filewirl.Studio-0.9.0-1.x86_64.rpm) |

The installers are not notarized by Apple or signed for Windows, so your system asks you to confirm the first launch. [Installation](docs/installation.md) has the steps, and `SHA256SUMS.txt` in each release has the checksums.

<details>
<summary>Install from a terminal</summary>

Each command downloads the same package and stops if its checksum is wrong.

macOS:

<!-- install:macos -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "9e5c348d20f9994e6e0534e5df7f02cc713f1bf5fffd7840780b499c95240dda  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

Windows (PowerShell):

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-0.9.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.9.0/Filewirl.Studio_0.9.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "f04bc76f9178eba38c836f48479deef370c5edf6d806b6b61f62048e76eb71b9") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

Linux (x86-64):

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "9e5c348d20f9994e6e0534e5df7f02cc713f1bf5fffd7840780b499c95240dda  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
```
<!-- /install -->

</details>

## What it does

| | |
| --- | --- |
| Images | Convert, compress, resize, crop, watermark, redact, adjust colours, combine and split |
| PDFs | Merge, split, reorder, compress, sign, fill forms, redact, repair, protect and unlock, page numbers, headers, watermarks, booklets, text from scans |
| Documents | Convert and merge Word, OpenDocument, RTF, Markdown, HTML, EPUB and slides |
| Spreadsheets | Convert Excel, ODS, CSV and TSV; filter, sort, clean and split tables |
| Audio and video | Convert, trim, join, split, change speed and volume, subtitles, GIFs, tags |
| Archives | Create, browse, extract and test ZIP, 7Z and TAR |
| Data and files | JSON, YAML, TOML and XML, checksums, duplicates, compare, batch rename, QR codes and barcodes |

Results are always new files. Filewirl does not change your originals or overwrite anything that is already there.

Some formats depend on your system, mostly HEIC and phone video. [Formats and limits](docs/capability-matrix.md) lists what each tool reads and writes, and [media formats](docs/media-formats.md) explains the video part.

### Studio and Wirl

**Studio** is the main window: pick a tool, preview the result, change settings and run it on one file or many.

**Wirl** is a small wheel of quick actions for the files you have selected. On macOS it lives in the menu bar. On Windows and Linux it opens from the file manager. Actions that need settings open in Studio with the files already loaded.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/wirl-dark.png">
    <img src="assets/screenshots/wirl-light.png" width="320" alt="The Wirl wheel on Windows and Linux, offering WebP, Compress, PNG, Make PDF, Resize and More tools for a photo">
  </picture>
</p>

### Command line

The same engine has a command line. It isn't in the installers yet, so build it as shown [below](#build-from-source):

```sh
filewirl convert photo.heic --to jpg
filewirl pdf merge a.pdf b.pdf
filewirl tool --list
```

## Privacy

The app has no telemetry, and History stays on your computer. It makes one kind of network request, a check for new versions on GitHub, which you can turn off. [Updates](docs/updates.md) describes exactly what is sent and how a download is verified.

## Build from source

You need the Rust toolchain from `rust-toolchain.toml`. Studio also needs Node.js 22.12 or newer and, on Windows and Linux, the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/RohitPulamarasetty/filewirl.git
cd filewirl
cargo build --release -p filewirl-cli
cargo test --workspace --locked
```

[Development](docs/development.md) covers Studio, the macOS app and the test suites. [Architecture](docs/architecture.md) explains how the parts fit together.

## Contributing

Bug reports and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). The most useful help right now is trying Filewirl on a real Windows or Linux desktop, which so far has mostly been tested on virtual machines. The [testing guide](docs/testing-guide.md) takes about 15 minutes. The [roadmap](docs/roadmap.md) lists what is missing.

If Filewirl is useful to you, you can support it through [GitHub Sponsors](https://github.com/sponsors/RohitPulamarasetty/) or [Buy Me a Coffee](https://www.buymeacoffee.com/rohitpulamarasetty).

## License

[Apache-2.0](LICENSE). The media engine is a separate LGPL build of FFmpeg, and other bundled projects keep their own licences; see the [third-party notices](THIRD_PARTY_NOTICES.md). The logo is covered by the [branding policy](assets/BRANDING.md).

Created by [Rohit Kumar Pulamarasetty](https://github.com/RohitPulamarasetty).
