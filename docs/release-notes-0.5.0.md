## Filewirl 0.5.0 preview

A reliability release for **macOS, Windows and Linux**. Filewirl is a free, offline set of everyday file tools (images, PDFs, documents, spreadsheets, archives, audio and video) with two ways in: **Studio**, the full app, and **Wirl**, a six-position quick-action wheel for the files you have picked. Nothing is uploaded and there is no account or tracking.

This is a preview. The installers are not notarized by Apple or signed with a Microsoft certificate, so your system may ask for approval on first launch (see the [install guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/installation.md)).

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-0.5.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_0.5.0_x64-setup.exe` | 64-bit Windows 11 (Windows 10 is untested) |
| Linux | `Filewirl.Studio_0.5.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; WebKitGTK 4.1 for the DEB and RPM (the AppImage bundles it) |

Check a download against `SHA256SUMS.txt`.

- **macOS:** open the DMG and drag Filewirl into Applications.
- **Windows:** run the installer and follow the steps.
- **Linux:** choose the package for your distribution and install it.

### What changed since 0.4.1

**Your files**

- Creating an archive from a folder keeps its folders. They used to be flattened.
- The table editor keeps every column you did not remove, including ones beyond the preview.
- Unpacked files keep the system's "downloaded from the internet" mark, and names Windows cannot store are made safe.

**The app**

- Opening a file shows it on its category page, with the tools that read it listed first.
- One upload screen for every tool.
- Windows and Linux: closing the window keeps Filewirl in the tray. Quit from the tray menu; "Install when I quit" now installs at that point.
- Closing the window never cancels a job that is saving files.
- macOS: opening Filewirl again shows Studio, Quit Filewirl quits Studio too, and updates restart the menu bar app.
- Search finds video to GIF and frames from video instead of calling them unfinished.

**Updates and speed**

- Update downloads resume after a dropped connection.
- AVIF saving is about a quarter faster.
- The Windows and Linux installers now include all third-party notices.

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
- Windows and Linux tray: new in this version and not yet tried by hand on a desktop.
- No AI or OCR features.

### Licences and source

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL 2.1 or later), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD with patent grant). The exact sources, checksums and build script are attached as `media-engine-sources.tar.gz`; you may replace `filewirl-media` with your own build of the same sources. All notices are under Settings, About, and in `THIRD_PARTY_NOTICES.md`.

Found a problem? Use [Tester feedback](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=tester_feedback.yml) or [Bug report](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=bug_report.yml). Please do not attach private files.
