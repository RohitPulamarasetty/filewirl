<p align="center">
  <img src="assets/brand/filewirl-192.png" width="96" height="96" alt="Filewirl">
</p>

<h1 align="center">Filewirl</h1>
<p align="center"><b>All your file tools. Entirely offline.</b><br>Convert, compress, edit and organise everyday files, offline and free.</p>

<p align="center">
  <a href="https://github.com/RohitPulamarasetty/filewirl/releases"><img src="https://img.shields.io/github/v/release/RohitPulamarasetty/filewirl?include_prereleases&amp;style=flat-square&amp;label=download&amp;color=5b6cff" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/RohitPulamarasetty/filewirl?style=flat-square&amp;color=75809a" alt="Apache-2.0"></a>
  <a href="https://github.com/RohitPulamarasetty/filewirl/actions/workflows/core.yml"><img src="https://github.com/RohitPulamarasetty/filewirl/actions/workflows/core.yml/badge.svg?branch=main" alt="Core tests"></a>
</p>

<p align="center">
  <a href="https://filewirl.vercel.app/">Website</a> ·
  <a href="https://filewirl.vercel.app/features">Every tool</a> ·
  <a href="https://github.com/RohitPulamarasetty/filewirl/releases">Download</a>
</p>

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/studio-home-dark.webp">
  <img src="website/assets/shots/studio-home-light.webp" alt="Filewirl Studio Home with tool search and file categories" width="49%">
</picture>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/studio-editor-dark.webp">
  <img src="website/assets/shots/studio-editor-light.webp" alt="Filewirl Studio editing an image with live preview" width="49%">
</picture>
</p>

## Why Filewirl

- **Private by design.** Files never leave your computer. No uploads, accounts or tracking.
- **Free, for real.** No daily caps, no watermarks, no paywall.
- **Safe by default.** Originals are never changed and existing files are never overwritten.
- **One place for everything.** Images, PDFs, documents, spreadsheets, data, archives, audio, video and file utilities.

## What's inside

| | |
|---|---|
| 🖼️ **Images** | Convert (JPEG, PNG, WebP, AVIF, HEIC, JPEG XL, TIFF, GIF, ICO), compress to a target size, resize, crop, watermark, redact, adjust colours |
| 📄 **PDFs** | Merge, split, organise pages, compress, protect, unlock, page numbers, watermarks, images to PDF, PDF to images and pictures out of PDFs |
| 📝 **Documents** | Word, OpenDocument, RTF, Markdown, HTML, EPUB and PowerPoint to PDF, DOCX, Markdown and more |
| 📊 **Sheets & data** | Excel, ODS, CSV and TSV conversion with sheet, encoding and delimiter choices and a table preview; edit tables (columns, filter, sort, find and replace); clean and split CSVs; JSON, YAML, TOML and XML |
| 🗜️ **Archives** | Create and extract ZIP, 7Z and TAR, with AES-256 passwords |
| 🎵 **Audio & video** | Convert, trim, normalise and join audio; re-encode and resize video (macOS in published builds) |
| 🧰 **Utilities** | Checksums, duplicate finder, file compare, batch rename, split and join large files, make and read QR codes |

Press <kbd>⌘K</kbd> and just type what you want, like “heic to jpg” or “under 100 KB”. On macOS, **Wirl** brings quick actions right to your files: a six-position wheel with up to five actions for the selection, and **More tools** to continue in Studio.

See the [full feature list](docs/features.md) and the [capability matrix](docs/capability-matrix.md) for what is verified and what is not.

## Download

| Platform | Status |
|---|---|
| macOS 13+ (Apple silicon and Intel) | Developer preview, available to download |
| Windows x64 | In testing; no public download yet |
| Linux x64 | In testing; no public download yet |

Wirl currently ships on macOS; Wirl for Windows and Linux is in development.

Get the latest macOS build from [Releases](https://github.com/RohitPulamarasetty/filewirl/releases) (Apple silicon and Intel, macOS 13+).

> [!NOTE]
> Filewirl is a developer preview. The app isn't notarized yet, so the first time you open it macOS may ask you to allow it in **System Settings › Privacy & Security**.

## Build from source

```sh
cargo run -p filewirl-cli -- tool --list
```

Full setup, tests and packaging are in the [development guide](docs/development.md). See [CONTRIBUTING.md](CONTRIBUTING.md), the [changelog](CHANGELOG.md) and the [security policy](SECURITY.md).

## License

[Apache-2.0](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md) · [Branding policy](assets/BRANDING.md)

Made by [Rohit Kumar Pulamarasetty](https://linktr.ee/rohitpulamarasetty). Copyright © 2026.
