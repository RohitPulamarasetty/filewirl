## Filewirl 0.3.0 preview

The first preview for **macOS, Windows and Linux**. Filewirl is a free, offline set of everyday file tools (images, PDFs, documents, spreadsheets, archives, audio and video) with two ways in: **Studio**, the full app, and **Wirl**, a six-position quick-action wheel for the files you have picked. Nothing is uploaded and there is no account or tracking.

This is a preview. The installers are not signed with a paid Apple or Microsoft certificate, so your system will warn you the first time (steps below).

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-0.3.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_0.3.0_x64-setup.exe` | 64-bit Windows 11 (Windows 10 is untested) |
| Linux | `Filewirl.Studio_0.3.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; a desktop with WebKitGTK 4.1 for the DEB and RPM (the AppImage bundles it) |

Check a download against `SHA256SUMS.txt`. The same values are on the [download page](https://filewirl.vercel.app/download).

### Install

- **macOS:** open the DMG and drag Filewirl into Applications. If macOS says it cannot verify the app, Control-click it, choose Open, then confirm.
- **Windows:** run the installer. If SmartScreen warns, choose More info, then Run anyway. It installs for your account only.
- **Linux:** AppImage: make it executable and run it. DEB: `sudo apt install ./Filewirl.Studio_0.3.0_amd64.deb`. RPM: `sudo dnf install ./Filewirl.Studio-0.3.0-1.x86_64.rpm`.

### What is in it

- 70+ tools, each with plain presets (Low, Standard, High, Custom) and an Advanced section, live previews, Reset, and results saved as new files beside the originals.
- Wirl: five actions chosen for the files you picked, plus **More tools**, which opens Studio with the same files in the same order. Simple conversions run directly; anything that needs settings opens the right Studio tool.
- Task search (Ctrl or Cmd K), History, light and dark themes, interface scaling.
- Audio and video through the bundled open-formats media engine: WebM (VP9), MKV, MP3, Opus, FLAC, WAV and more.
- Optional notifications for finished and failed jobs and for new versions, each switchable in Settings.

### Known limitations

- Not signed or notarized with a paid Apple or Microsoft certificate (see Install). In-app updates are verified against Filewirl's own signing key: macOS, the Windows installer and the Linux AppImage can update themselves; DEB and RPM installs are told about new versions and update through your package manager. A real update has not yet been tested from this release to a later one.
- The media engine is the open-formats build: it cannot read or write H.264, HEVC or AAC video and sound. On macOS, Apple's own converter still handles MP4, MOV, M4V and M4A. On Windows and Linux, convert such files first.
- Windows and Linux were installed, run, processed and uninstalled by automated tests on clean machines, but not by hand on every desktop. Wirl's file-manager menus, drag and drop, notifications and multi-monitor placement need real-world reports (see the [testing guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md)).
- Linux: tested on Ubuntu 22.04 and Fedora 42 images; Wayland and ARM are untested.
- No AI or OCR features.

### Licences and source

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL 2.1 or later), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD with patent grant). The exact sources, checksums and build script are attached as `media-engine-sources.tar.gz`; you may replace `filewirl-media` with your own build of the same sources. All notices are under Settings, About, and in `THIRD_PARTY_NOTICES.md`.

Found a problem? Use [Tester feedback](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=tester_feedback.yml) or [Bug report](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=bug_report.yml). Please do not attach private files.

