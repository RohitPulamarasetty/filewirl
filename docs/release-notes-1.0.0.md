> **Status:** not published.

## Filewirl 1.0.0

Version 1.0.0 is about the app as a whole, not new tools. Studio, Wirl and the website have a new shared design with larger text, and the parts that got in the way are gone. The 89 tools are the same ones as in 0.9.0.

### Better

- Text is larger, and the whole interface can still be scaled from 75% to 200% in Settings.
- Panels are flat, with fewer frames, shadows and labels. Colour is kept for icons, selection and the main button.
- Home is shorter: search, a place to drop files, the tools you use most and your last tasks.
- All tools is one list, grouped by kind of file.
- Settings and About are easier to scan.
- Wirl looks the same on macOS, Windows and Linux.
- Animations are shorter, and none of them play when your system asks for reduced motion.
- Studio's first page appears sooner than in 0.9.0.

### Fixed

- Opening Settings, History or All tools and coming back reset the tool you were using. Your settings and results now stay.
- A page range outside the document names the pages the PDF has.
- Folders unpacked from a download keep the system's download mark, so macOS checks an unpacked app before it starts. Studio shows such a folder in Finder and doesn't open it.
- **Clear temporary files** also removes what an interrupted video or sound task left behind.
- "Preparing the text reader" could appear during a later run of Read text in scans.

The [changelog](https://github.com/RohitPulamarasetty/filewirl/blob/main/CHANGELOG.md) has the full list.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-1.0.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_1.0.0_x64-setup.exe` | 64-bit Windows 11 |
| Linux | `Filewirl.Studio_1.0.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; the DEB and RPM need WebKitGTK 4.1 |

<!-- signing -->The signing status of each installer is written here when it is built.<!-- /signing --> You can check a download against `SHA256SUMS.txt` or with `gh attestation verify <file> -R RohitPulamarasetty/filewirl`.

If you have 0.9.0, Studio offers the update by itself on macOS, on Windows and with the AppImage.

### Good to know

- HEIC and phone video depend on your system. On Windows they need Microsoft's HEIF and HEVC extensions; on Linux, libheif and FFmpeg. See [media formats](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/media-formats.md).
- Every tool was run in the real window on an Apple silicon Mac. Windows, Linux and Intel Macs are tested automatically but not by hand. If you use one of those, a [quick test](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md) helps a lot.
- [Formats and limits](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/capability-matrix.md) has the rest.

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD). Its sources are attached as `media-engine-sources.tar.gz`, and all notices are under Settings, About.

Found a problem? [Report it](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose). Please don't attach private files.
