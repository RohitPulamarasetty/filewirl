<p align="center">
  <img src="assets/brand/filewirl-192.png" width="96" height="96" alt="Filewirl logo">
</p>

<h1 align="center">Filewirl</h1>

<p align="center"><b>The free, offline and open-source file toolkit.</b><br>Your files. Your device. Your control.</p>

<p align="center">
  <a href="https://github.com/RohitPulamarasetty/filewirl/releases/latest"><img src="https://img.shields.io/github/v/release/RohitPulamarasetty/filewirl?label=release&color=4f46e5" alt="Latest release"></a>
  <a href="https://github.com/RohitPulamarasetty/filewirl/actions/workflows/core.yml"><img src="https://github.com/RohitPulamarasetty/filewirl/actions/workflows/core.yml/badge.svg?branch=main" alt="Engine tests"></a>
  <a href="https://github.com/RohitPulamarasetty/filewirl/releases"><img src="https://img.shields.io/github/downloads/RohitPulamarasetty/filewirl/total?label=GitHub%20downloads&color=4f46e5" alt="Downloads from GitHub releases"></a>
  <a href="https://github.com/RohitPulamarasetty/filewirl/stargazers"><img src="https://img.shields.io/github/stars/RohitPulamarasetty/filewirl?label=stars&color=4f46e5" alt="GitHub stars"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-4f46e5" alt="Apache-2.0 license"></a>
</p>

<p align="center">
  <a href="https://filewirl.app/">Website</a> ·
  <a href="https://filewirl.app/download">Download</a> ·
  <a href="https://filewirl.app/features">Tools</a> ·
  <a href="https://filewirl.app/wirl">Wirl</a> ·
  <a href="https://filewirl.app/docs">Docs</a> ·
  <a href="https://filewirl.app/blog">Blog</a> ·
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

Filewirl is a desktop app with 89 tools for images, PDFs, documents, spreadsheets, archives, audio and video. It works offline: nothing is uploaded, and there is no account, watermark or paid tier.

Converting a photo or merging two PDFs shouldn't mean handing a private file to a website, or installing a different program for each job. Filewirl does those jobs on your computer. For a quick one, select the files and open **Wirl**, a small wheel of actions. For previews, exact settings and big batches, open **Studio**.

**Contents:** [Install](#install) · [Wirl and Studio](#wirl-and-studio) · [Tools](#tools) · [How it treats your files](#how-it-treats-your-files) · [Keyboard](#keyboard) · [Command line](#command-line) · [Privacy](#privacy) · [Limits](#good-to-know) · [Build](#build-from-source) · [Documentation](#documentation) · [Contributing](#contributing)

## Install

Filewirl 1.2.0 is available for macOS, Windows and Linux.

| System | Needs | File |
| --- | --- | --- |
| macOS | macOS 13 or later, Apple silicon or Intel | [Universal DMG](https://github.com/RohitPulamarasetty/filewirl/releases/download/v1.2.0/Filewirl-1.2.0-macos-universal.dmg) |
| Windows | 64-bit Windows 11 | [Installer](https://github.com/RohitPulamarasetty/filewirl/releases/download/v1.2.0/Filewirl.Studio_1.2.0_x64-setup.exe) |
| Linux | 64-bit x86 | [AppImage](https://github.com/RohitPulamarasetty/filewirl/releases/download/v1.2.0/Filewirl.Studio_1.2.0_amd64.AppImage), [DEB](https://github.com/RohitPulamarasetty/filewirl/releases/download/v1.2.0/Filewirl.Studio_1.2.0_amd64.deb), [RPM](https://github.com/RohitPulamarasetty/filewirl/releases/download/v1.2.0/Filewirl.Studio-1.2.0-1.x86_64.rpm) |

The installers are not notarized by Apple or signed for Windows, so your system asks you to confirm the first launch. [Installation](docs/installation.md) has the steps, and `SHA256SUMS.txt` in each release has the checksums.

<details>
<summary>Install from a terminal</summary>

Each command downloads the same package and stops if its checksum is wrong.

macOS:

<!-- install:macos -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "99f83755a6957fa66cd0dd99dc43b897f3dcf546a448999955e0239ea80dc31b  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

Windows (PowerShell):

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-1.2.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v1.2.0/Filewirl.Studio_1.2.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "4a078f01a376912c9b18dcfcc64b1a04409f3105fbee6ed919cf87c8fac9956a") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

Linux (x86-64):

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "99f83755a6957fa66cd0dd99dc43b897f3dcf546a448999955e0239ea80dc31b  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
```
<!-- /install -->

</details>

## Wirl and Studio

There are two ways to use Filewirl, and both run the same tools.

**Wirl** is a small wheel of quick actions for the files you have selected. On macOS it lives in the menu bar. On Windows and Linux, hold Shift while you drag files, or use the file manager's menu. Actions that need settings open in Studio with the files already loaded.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/wirl-dark.png">
    <img src="assets/screenshots/wirl-light.png" width="320" alt="The Wirl wheel, offering WebP, Compress, PNG, Make PDF, Resize and More tools for a photo">
  </picture>
</p>

**Studio** is the main window. Pick a tool or search for what you want to do, drop your files, check the preview and save.

Drop one file, many files or a folder on any page. Files that belong to the open page are added there, and everything else goes to the tools that open it. The bar at the top shows what is chosen, and lets you add files, take one off or clear them all.

A tool keeps its settings while you look at another page. When you close Filewirl, it forgets the chosen files, the tool settings and any passwords. It remembers your theme and other preferences, favourite and recent tools, the layout of Combine images and Split image, saved signatures and image looks, and History if that is on.

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="website/assets/shots/studio-editor-dark-1600.webp">
  <img src="website/assets/shots/studio-editor-light-1600.webp" alt="Converting an image in Studio, with the preview on the left and the settings on the right" width="92%">
</picture>
</p>

## Tools

| | |
| --- | --- |
| **Images** | Convert, compress to a size, resize, crop, watermark, redact, adjust colours, combine and split |
| **PDFs** | Merge, split, reorder, compress, sign, fill forms, redact, repair, protect and unlock, page numbers, headers, watermarks, booklets, text from scans |
| **Documents** | Convert and combine Word, OpenDocument, RTF, Markdown, HTML, EPUB and slides |
| **Spreadsheets** | Convert Excel, ODS, CSV and TSV; filter, sort, clean and split tables |
| **Audio and video** | Convert, trim, join, split, change speed and volume, subtitles, GIFs, tags |
| **Archives** | Create, browse, extract and test ZIP, 7Z and TAR |
| **Data and files** | JSON, YAML, TOML and XML, checksums, duplicates, compare, batch rename, QR codes and barcodes |

Most tools take many files at once and show a preview before you save.

<details>
<summary><b>Every tool, with a page for each</b></summary>
<br>

| Group | Tools |
| --- | --- |
| **Images** | [Convert images](https://filewirl.app/tools/convert-images) · [Compress images](https://filewirl.app/tools/compress-images) · [Resize images](https://filewirl.app/tools/resize-images) · [Crop images](https://filewirl.app/tools/crop-images) · [Rotate and flip](https://filewirl.app/tools/rotate-and-flip) · [Adjust colours](https://filewirl.app/tools/adjust-colours) · [Enhance images](https://filewirl.app/tools/enhance-images) · [Watermark images](https://filewirl.app/tools/watermark-images) · [Canvas and borders](https://filewirl.app/tools/canvas-and-borders) · [Image metadata](https://filewirl.app/tools/image-metadata) · [Blur and redact](https://filewirl.app/tools/blur-and-redact) · [Extract colours](https://filewirl.app/tools/extract-colours) · [Create icons](https://filewirl.app/tools/create-icons) · [Combine images](https://filewirl.app/tools/combine-images) · [Split image](https://filewirl.app/tools/split-image) · [Images to PDF](https://filewirl.app/tools/images-to-pdf) · [Extract GIF frames](https://filewirl.app/tools/extract-gif-frames) |
| **PDFs** | [Organise PDF pages](https://filewirl.app/tools/organise-pdf-pages) · [Merge PDFs](https://filewirl.app/tools/merge-pdfs) · [Split PDF](https://filewirl.app/tools/split-pdf) · [PDF to images](https://filewirl.app/tools/pdf-to-images) · [Extract PDF pages](https://filewirl.app/tools/extract-pdf-pages) · [Rotate PDF](https://filewirl.app/tools/rotate-pdf) · [Compress PDF](https://filewirl.app/tools/compress-pdf) · [PDF properties](https://filewirl.app/tools/pdf-properties) · [Protect PDF](https://filewirl.app/tools/protect-pdf) · [Add page numbers](https://filewirl.app/tools/add-page-numbers) · [Watermark PDF](https://filewirl.app/tools/watermark-pdf) · [Sign and add to PDF](https://filewirl.app/tools/sign-and-add-to-pdf) · [Fill PDF form](https://filewirl.app/tools/fill-pdf-form) · [Redact PDF](https://filewirl.app/tools/redact-pdf) · [Headers and footers](https://filewirl.app/tools/headers-and-footers) · [Image watermark on PDF](https://filewirl.app/tools/image-watermark-on-pdf) · [Resize PDF pages](https://filewirl.app/tools/resize-pdf-pages) · [Unlock PDF](https://filewirl.app/tools/unlock-pdf) |
| **Documents and slides** | [Extract PDF text](https://filewirl.app/tools/extract-pdf-text) · [Pages per sheet](https://filewirl.app/tools/pages-per-sheet) · [Read text in scans](https://filewirl.app/tools/read-text-in-scans) · [Crop PDF](https://filewirl.app/tools/crop-pdf) · [Compress PDF to a size](https://filewirl.app/tools/compress-pdf-to-a-size) · [Convert documents](https://filewirl.app/tools/convert-documents) · [Combine documents](https://filewirl.app/tools/combine-documents) · [Convert ebooks](https://filewirl.app/tools/convert-ebooks) · [Extract embedded media](https://filewirl.app/tools/extract-embedded-media) · [Convert presentations](https://filewirl.app/tools/convert-presentations) · [Repair PDF](https://filewirl.app/tools/repair-pdf) |
| **Spreadsheets** | [Convert spreadsheets](https://filewirl.app/tools/convert-spreadsheets) · [Combine spreadsheets](https://filewirl.app/tools/combine-spreadsheets) · [Edit a table](https://filewirl.app/tools/edit-a-table) · [Merge CSV files](https://filewirl.app/tools/merge-csv-files) · [Split CSV](https://filewirl.app/tools/split-csv) · [Clean CSV](https://filewirl.app/tools/clean-csv) |
| **Data and text** | [Convert data files](https://filewirl.app/tools/convert-data-files) · [Format or minify data](https://filewirl.app/tools/format-or-minify-data) · [Fix text encoding](https://filewirl.app/tools/fix-text-encoding) · [Base64 encode or decode](https://filewirl.app/tools/base64-encode-or-decode) |
| **Archives** | [Create an archive](https://filewirl.app/tools/create-an-archive) · [Extract an archive](https://filewirl.app/tools/extract-an-archive) · [Check an archive](https://filewirl.app/tools/check-an-archive) · [Convert archives](https://filewirl.app/tools/convert-archives) |
| **Audio** | [Convert audio](https://filewirl.app/tools/convert-audio) · [Join audio](https://filewirl.app/tools/join-audio) · [Split audio](https://filewirl.app/tools/split-audio) · [Edit audio tags](https://filewirl.app/tools/edit-audio-tags) |
| **Video** | [Convert video](https://filewirl.app/tools/convert-video) · [Split video](https://filewirl.app/tools/split-video) · [Join videos](https://filewirl.app/tools/join-videos) · [Edit a GIF](https://filewirl.app/tools/edit-a-gif) · [Video to pictures](https://filewirl.app/tools/video-to-pictures) · [Video to audio](https://filewirl.app/tools/video-to-audio) · [Remove sound from video](https://filewirl.app/tools/remove-sound-from-video) · [Add audio to video](https://filewirl.app/tools/add-audio-to-video) · [Remove media metadata](https://filewirl.app/tools/remove-media-metadata) · [Convert subtitles](https://filewirl.app/tools/convert-subtitles) · [Extract subtitles](https://filewirl.app/tools/extract-subtitles) · [Add subtitles to video](https://filewirl.app/tools/add-subtitles-to-video) |
| **File utilities** | [Verify a file](https://filewirl.app/tools/verify-a-file) · [Checksum manifest](https://filewirl.app/tools/checksum-manifest) · [Verify a checksum list](https://filewirl.app/tools/verify-a-checksum-list) · [Find duplicates](https://filewirl.app/tools/find-duplicates) · [Compare files](https://filewirl.app/tools/compare-files) · [Rename files](https://filewirl.app/tools/rename-files) · [File information](https://filewirl.app/tools/file-information) · [Split a file](https://filewirl.app/tools/split-a-file) · [Make QR codes](https://filewirl.app/tools/make-qr-codes) · [Read QR codes](https://filewirl.app/tools/read-qr-codes) · [Make barcodes](https://filewirl.app/tools/make-barcodes) · [Read barcodes](https://filewirl.app/tools/read-barcodes) · [Join file parts](https://filewirl.app/tools/join-file-parts) |

</details>

[Formats and limits](docs/capability-matrix.md) lists what each group reads and writes. Some formats depend on your system, mostly HEIC and phone video; [media formats](docs/media-formats.md) explains that part.

## How it treats your files

- **Your originals stay as they are.** Results are new files. Rename files can rename the originals if you choose that, and asks first.
- **Nothing is overwritten.** If the name is taken, the result becomes `photo-1.webp`, then `photo-2.webp`.
- **Results are checked before you get them.** An image is decoded again, a PDF is reopened and an archive is listed before the file receives its final name.
- **A failed or cancelled job leaves nothing behind.** In a batch, one damaged file doesn't stop the others, and files finished before you cancel are kept.
- **Private details are left out.** Saved photos lose their location and camera data unless you choose to keep them.

## Keyboard

Use <kbd>⌘</kbd> on a Mac and <kbd>Ctrl</kbd> on Windows and Linux.

| Keys | Action |
| --- | --- |
| <kbd>⌘</kbd> <kbd>K</kbd> | Search tools |
| <kbd>⌘</kbd> <kbd>1</kbd> to <kbd>5</kbd> | Home, Images, PDF, File utilities, History |
| <kbd>⌘</kbd> <kbd>[</kbd> and <kbd>]</kbd> | Back and forward |
| <kbd>⌘</kbd> <kbd>&#92;</kbd> | Show or hide the sidebar |
| <kbd>⌘</kbd> <kbd>+</kbd>, <kbd>−</kbd>, <kbd>0</kbd> | Larger, smaller or normal interface |
| <kbd>⌘</kbd> <kbd>Z</kbd> | Undo while arranging or editing PDF pages |

## Command line

The same engine has a command line. It isn't in the installers yet, so build it as shown [below](#build-from-source):

```sh
filewirl convert photo.png --to webp
filewirl pdf merge a.pdf b.pdf
filewirl tool csv-clean list.csv --to csv
filewirl tool --list
```

Results follow the same rules as in the app: new files, never an overwrite. `filewirl --help` and `filewirl pdf --help` list the rest.

## Privacy

The app has no telemetry, and History stays on your computer. The only thing it uses the network for is updates: a daily check for new versions on GitHub, which you can turn off, and the download when you ask for one. [Updates](docs/updates.md) describes exactly what is sent and how a download is verified.

Damaged and hostile files are a risk for any converter, so each job runs in its own process, away from the window. The [security notes](docs/security.md) explain the design, and the [security policy](SECURITY.md) says how to report a problem privately.

## Good to know

- HEIC, H.264, HEVC and AAC come from your system. Windows needs Microsoft's extensions for HEIC and HEVC, and Linux needs libheif and FFmpeg. If something is missing, the tool names it.
- Reading text in scans uses the recogniser on your computer. The Linux packages bring their own for English, and use an installed Tesseract for other languages.
- Document conversion keeps headings, lists, tables, links and pictures, but not the exact page layout.
- A signature is a picture or typed name on the page, not a certificate.
- RAR, camera RAW and the old `.doc` and `.ppt` formats aren't supported. The [roadmap](docs/roadmap.md) lists what is wanted next.

## Build from source

You need the Rust toolchain from `rust-toolchain.toml`. Studio also needs Node.js 22.12 or newer and, on Windows and Linux, the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/RohitPulamarasetty/filewirl.git
cd filewirl
cargo build --release -p filewirl-cli
cargo test --workspace --locked
```

| Folder | What is in it |
| --- | --- |
| [`crates/core`](crates/core) | The engine, in Rust: every format, edit and tool, with no network code |
| [`crates/cli`](crates/cli) | The `filewirl` command and the worker that writes files for the apps |
| [`apps/studio`](apps/studio) | Studio, and Wirl on Windows and Linux: Svelte and Tauri |
| [`apps/macos`](apps/macos) | The macOS menu bar app and its Wirl: Swift and AppKit |
| [`scripts`](scripts) | Builds, packaging and the larger test suites |
| [`website`](website) | The site at filewirl.app |

## Documentation

| Using Filewirl | Working on it |
| --- | --- |
| [Installation](docs/installation.md) | [Development](docs/development.md) |
| [Formats and limits](docs/capability-matrix.md) | [Architecture](docs/architecture.md) |
| [Media formats](docs/media-formats.md) | [Security notes](docs/security.md) |
| [Platforms](docs/platforms.md) | [Releasing](docs/releasing.md) |
| [Updates](docs/updates.md) | [Code signing](docs/code-signing-policy.md) |
| [Roadmap](docs/roadmap.md) | [Licensing](docs/licensing.md) |
| [Getting help](SUPPORT.md) | [The website](website/README.md) |

## Contributing

Bug reports and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). The most useful help right now is trying Filewirl on a real Windows or Linux desktop, which so far has mostly been tested on virtual machines. The [testing guide](docs/testing-guide.md) takes about 15 minutes.

If Filewirl is useful to you, you can support it through [GitHub Sponsors](https://github.com/sponsors/RohitPulamarasetty/) or [Buy Me a Coffee](https://www.buymeacoffee.com/rohitpulamarasetty).

## License

[Apache-2.0](LICENSE). The media engine is a separate LGPL build of FFmpeg, and other bundled projects keep their own licences; see the [third-party notices](THIRD_PARTY_NOTICES.md). The logo is covered by the [branding policy](assets/BRANDING.md).

Created by [Rohit Kumar Pulamarasetty](https://github.com/RohitPulamarasetty).
