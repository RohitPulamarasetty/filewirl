## Filewirl 1.3.0

> **Status:** not published.

Version 1.3.0 opens files that earlier versions refused for their size, colours or structure. It adds no tools.

### Changed

- **A clearer icon.** The page and orbit are now flat on a violet-blue tile, with heavier drawings for small sizes, so Filewirl can be found in the Dock, the taskbar and a row of browser tabs.
- **Picture size follows your computer.** 268 million pixels with 4 GB of memory, 536 million with 8 GB, and more above that. The old limit of 150 million refused some photos of 3 MB and less.
- **Print, HDR and 16-bit pictures open in every image tool**, with CMYK, grey, ProPhoto and table colour profiles. The result says when colours had to be converted.
- **More PDF at once.** Save every page as a picture, up to A0 at 300 ppi, and place a picture of any size and format in a page.
- **10,000 files in one selection** instead of 1,000.
- GIFs can have 65,535 frames instead of 200. SVGs with embedded pictures, a doctype or links are drawn.
- A file is read by its contents, so a wrong extension no longer matters.

### Fixed

- **Unpacking a `.gz` or `.tar.gz` made of several joined parts kept only the first part** and reported success. If you unpacked rotated logs with an earlier version, unpack them again.
- Text in Indian scripts and Arabic could fall apart in PDFs, watermarks and SVGs, and copy as wrong letters. Picture watermarks now take these scripts too.
- Videos keep their colours. On a Mac without FFmpeg and on Windows, many MP4 and MOV files had greens and purples visibly off or were too bright, and so were JPG frames of some HD videos on every system.
- ZIP archives from Windows with files over 2 GB were called damaged. Archives over 64 GB were refused.
- When a tool uses only the first page or frame of a file, the result says so.
- CSV files with Excel's `sep=;` line, YAML with labels such as `!Ref`, and XML with a `<!DOCTYPE` line are read.
- A job waiting behind another one gave up after five minutes.
- macOS: some good videos and plain AVI films were called damaged.
- macOS: the card with the result was cut off when a job finished almost at once.

The [changelog](https://github.com/RohitPulamarasetty/filewirl/blob/main/CHANGELOG.md) has the full list.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-1.3.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_1.3.0_x64-setup.exe` | 64-bit Windows 11 |
| Linux | `Filewirl.Studio_1.3.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; the DEB and RPM need WebKitGTK 4.1 |

<!-- signing -->The signing status of each installer is written here when it is built.<!-- /signing --> You can check a download against `SHA256SUMS.txt` or with `gh attestation verify <file> -R RohitPulamarasetty/filewirl`.

If you have 0.9.0 or newer, Studio offers the update by itself on macOS, on Windows and with the AppImage.

### Good to know

- HEIC and phone video depend on your system. On Windows they need Microsoft's HEIF and HEVC extensions; on Linux, libheif and FFmpeg. See [media formats](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/media-formats.md).
- The drag gesture was tested with real file managers: File Explorer, Thunar, Nautilus, PCManFM-Qt and Dolphin under X11. Native Wayland windows hide a drag from other programs, so there Wirl opens from the file manager's menu.
- Windows, Linux and Intel Macs are tested automatically but not by hand. If you use one of those, a [quick test](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md) helps a lot.
- [Formats and limits](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/capability-matrix.md) has the rest.

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD). Its sources are attached as `media-engine-sources.tar.gz`, and all notices are under Settings, About.

Found a problem? [Report it](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose). Please don't attach private files.
