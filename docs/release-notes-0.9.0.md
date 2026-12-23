> **Status:** not published.

## Filewirl 0.9.0

Filewirl for **macOS, Windows and Linux**: free, offline tools for images, PDFs, documents, spreadsheets, archives, audio and video. **Studio** is the full app, now with 89 tools; **Wirl** is a quick-action wheel for the files you have picked. Nothing is uploaded and there is no account.

### New since 0.8.0

**2 new tools**

- **Read text in scans** makes a searchable PDF from scans, photos and screenshots, or saves the words as text, Markdown, Word or JSON. It runs on your computer with the recogniser your system has.
- **Pages per sheet** puts 2 to 16 PDF pages on each sheet, or lays them out as a booklet to print and fold.

**More you can do**

- Photos with their own colour profile, as phones and cameras save them, convert to AVIF, HEIC, GIF, BMP, JXL and ICO. The colours are converted to sRGB, and the app says so.

**Better and fixed**

- Joining videos into MP4 on a Mac without FFmpeg works from Studio; it was refused before.
- After opening a list with the mouse on a Mac, the arrow keys, Return and Escape work in it.
- A tool used earlier no longer announces the work of another one.
- Pictures are shown before their text or codes are read, and appear small in the file list.
- Studio opens where it was and as large as it was.
- The first use of Read text in scans on a Mac can take about 15 seconds while macOS prepares its recogniser, and the app says so.
- A preview that is still loading never holds up a save.
- When a setting makes a result impossible, the main button says why before anything runs.
- Notifications count down only while the window is in view.
- Settings and History stay open to visit while files are worked on. The notice leads back to the tool and says when the work is finished.
- WebP quality works in Combine images and Split image; it was ignored before.
- A video crop larger than the picture is refused with the reason, instead of being called a damaged file.
- Reset clears every setting of a tool, and is in the same place in all of them.
- The file list has one scroller and always shows its last file, tool cards show their whole description, and Home's light theme is softer.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-0.9.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_0.9.0_x64-setup.exe` | 64-bit Windows 11 (Windows 10 is untested) |
| Linux | `Filewirl.Studio_0.9.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; the DEB and RPM need WebKitGTK 4.1 |

<!-- signing -->The signing status of each installer is written here when it is built.<!-- /signing --> Check downloads against `SHA256SUMS.txt` or with `gh attestation verify <file> -R RohitPulamarasetty/filewirl`. In-app updates are verified against Filewirl's own signing key.

### Known limitations

- Redaction removes marked areas only; check the saved file. A visual signature does not prove who signed.
- PDF repair cannot bring back lost data. Barcode reading needs a sharp, straight picture. Picture subtitles cannot be turned into text.
- On macOS a test program works through every tool in the app's own window on Apple silicon, and the saved files are read by other software. The Intel half is built and checked automatically, not run on an Intel Mac by hand.
- Windows and Linux are tested by automated checks on virtual machines, not by hand on physical desktops ([testing guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md)). Wayland and ARM Linux are untested.
- HEIC on Linux needs libheif and an HEVC plugin, and on Windows Microsoft's HEIF Image Extensions and HEVC Video Extensions. Video formats also depend on the computer: HEVC on Windows needs Microsoft's extension, Linux uses an installed FFmpeg, and ProRes outside a Mac needs an installed FFmpeg. On a Mac without FFmpeg, MP4 has size presets but no quality, bitrate or target size. HDR video is saved as standard 8-bit without tone mapping. AVIF works everywhere and is as small as HEIC.
- Wirl on macOS suggests only some of the new tools; the rest are in Studio.
- Converting from PDF carries over text only. Word and PowerPoint previews are approximate; `.doc` and `.ppt` are not read.
- Spreadsheets past 20 million cells or 256 MB of text are refused.
- Reading text in scans depends on the system: its languages and accuracy are the computer's own. Linux needs Tesseract installed, and Windows needs text recognition for one of your languages. Handwriting is often read wrongly.
- Pages per sheet does not carry over links, bookmarks or form fields.
- No AI features.

### Licences and source

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL 2.1 or later), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD with patent grant). Its sources and build script are attached as `media-engine-sources.tar.gz`. All notices are under Settings, About.

Found a problem? [Report it](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose). Please do not attach private files.
