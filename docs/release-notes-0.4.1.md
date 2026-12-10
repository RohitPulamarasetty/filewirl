## Filewirl 0.4.1 preview

A fix release for **macOS, Windows and Linux**. Filewirl is a free, offline set of everyday file tools (images, PDFs, documents, spreadsheets, archives, audio and video) with two ways in: **Studio**, the full app, and **Wirl**, a six-position quick-action wheel for the files you have picked. Nothing is uploaded and there is no account or tracking.

This is a preview. The installers are not notarized by Apple or signed with a Microsoft certificate, so your system may ask for approval on first launch (see the [install guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/installation.md)).

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-0.4.1-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_0.4.1_x64-setup.exe` | 64-bit Windows 11 (Windows 10 is untested) |
| Linux | `Filewirl.Studio_0.4.1_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; WebKitGTK 4.1 for the DEB and RPM (the AppImage bundles it) |

Check a download against `SHA256SUMS.txt`.

- **macOS:** open the DMG and drag Filewirl into Applications.
- **Windows:** run the installer and follow the steps.
- **Linux:** choose the package for your distribution and install it.

### What changed since 0.4.0

**Document conversion keeps much more of your file**

- Pictures in Word, PowerPoint, OpenDocument and e-book files are carried into PDF, Word, ODT, RTF and HTML. They used to disappear without a word.
- Lists made with Word styles stay lists, and OpenDocument numbered and bulleted lists are no longer swapped.
- Merged table cells no longer shift the columns, and wide tables in PDF stay readable.
- Text boxes and filled-in form fields in Word files are no longer skipped.
- Converting a PDF to Word or text keeps whole lines instead of one word per line. Right-to-left text reads in order, and rotated pages give their text.

**Other fixes**

- Files opened from Finder arrive whichever screen Studio is showing, and slides open under Presentations.
- 5.1 surround audio can be saved as AAC and M4A.
- Video conversion offers only formats it can make from the chosen file.
- YAML `<<` merge keys are applied.
- A clearer message for 16-bit images.
- macOS: video previews show the first frame instead of a black box, and short clips show their length as 00:02.

### Known limitations

- Not notarized or signed with a paid certificate. In-app updates are verified against Filewirl's own signing key: macOS, the Windows installer and the Linux AppImage can update themselves; DEB and RPM installs are told about new versions and update through your package manager.
- The media engine is the open-formats build: it cannot read or write H.264, HEVC or AAC video and sound. On macOS, Apple's own converter still handles MP4, MOV, M4V and M4A. On Windows and Linux, convert such files first.
- Windows and Linux were installed, run, processed, upgraded and uninstalled by automated tests on clean machines, but not by hand on every desktop. Wirl's file-manager menus, drag and drop, notifications and multi-monitor placement need real-world reports (see the [testing guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md)).
- Linux: Ubuntu 22.04 and Fedora 42 images; Wayland and ARM are untested.
- Converting a PDF carries over its text only, not its pictures or layout.
- EMF, WMF and SVG pictures inside documents can't be drawn; Filewirl says how many it left out. Markdown and plain text hold no pictures.
- Copying Hindi and some other Indic text out of a PDF that Filewirl made can repeat letters, though the page reads correctly.
- Word and PowerPoint previews are approximate: charts, effects and some fonts differ.
- Legacy `.doc` and `.ppt` files are not read.
- No AI or OCR features.

### Licences and source

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL 2.1 or later), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD with patent grant). The exact sources, checksums and build script are attached as `media-engine-sources.tar.gz`; you may replace `filewirl-media` with your own build of the same sources. All notices are under Settings, About, and in `THIRD_PARTY_NOTICES.md`.

Found a problem? Use [Tester feedback](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=tester_feedback.yml) or [Bug report](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=bug_report.yml). Please do not attach private files.
