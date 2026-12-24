## Filewirl 0.9.0

This release adds two PDF tools, gives Home, Settings and About a new design, and fixes a long list of small problems found by testing every tool in the real window.

**Already have 0.9.0?** This build replaces the first one from 24 December 2026. The version number is the same, so the app can't offer it as an update. Download it again to get the new Home and the latest fixes.

### New

- **Read text in scans** makes scanned PDFs, photos and screenshots searchable, or saves the words as text, Markdown, Word or JSON. It works offline with the recogniser your system already has.
- **Pages per sheet** puts 2 to 16 PDF pages on each sheet, or lays them out as a booklet to print and fold.
- Photos with their own colour profile, as phones and cameras save them, can be saved as AVIF, HEIC, GIF, BMP, JXL and ICO. The colours are converted to sRGB.

That makes 89 tools.

### Better

- Home starts with search and a drop area side by side, then **Most used**: the tools you open most often, worked out on your computer only. Your last tasks and a few tools to try come next.
- Settings and About have a new layout that uses the whole window.
- Studio opens where you left it, at the same size.
- You can open Settings and History while files are being processed. The notice leads back to the tool and tells you when it's done.
- When a setting can't work, the main button says why before you run anything.
- You see the picture before its text or codes are read, and pictures have thumbnails in the file list.
- Combine images and Split image have Reset, like the other tools.

### Fixed

- Page thumbnails in the PDF tools could cover each other and their labels.
- Stopping Read text in scans works at once, even while the system is still loading its recogniser.
- Joining videos into MP4 on a Mac without FFmpeg was refused.
- WebP quality was ignored in Combine images and Split image.
- A video crop larger than the picture was called a damaged file.
- A preview that was still loading could hold up a save.
- Lists opened with the mouse on a Mac didn't respond to the keyboard.
- A tool used earlier could announce the work of another one, and a closed notice could come back.
- With Stage Manager on a Mac, Wirl's messages disappeared behind other apps.

The [changelog](https://github.com/RohitPulamarasetty/filewirl/blob/main/CHANGELOG.md) has the full list.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-0.9.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_0.9.0_x64-setup.exe` | 64-bit Windows 11 |
| Linux | `Filewirl.Studio_0.9.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; the DEB and RPM need WebKitGTK 4.1 |

<!-- signing -->The signing status of each installer is written here when it is built.<!-- /signing --> You can check a download against `SHA256SUMS.txt` or with `gh attestation verify <file> -R RohitPulamarasetty/filewirl`.

### Good to know

- Read text in scans is as good as your system's recogniser. It does well with clean print and poorly with handwriting. Linux needs Tesseract, and Windows needs text recognition for your language. The first use on a Mac can take about 15 seconds.
- Pages per sheet doesn't carry over links, bookmarks or form fields.
- HEIC and phone video depend on your system. On Windows they need Microsoft's HEIF and HEVC extensions; on Linux, libheif and FFmpeg. See [media formats](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/media-formats.md).
- Every tool was run in the real window on an Apple silicon Mac. Windows, Linux and Intel Macs are tested automatically but not by hand. If you use one of those, a [quick test](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md) helps a lot.
- [Formats and limits](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/capability-matrix.md) has the rest.

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD). Its sources are attached as `media-engine-sources.tar.gz`, and all notices are under Settings, About.

Found a problem? [Report it](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose). Please don't attach private files.
