## Filewirl 1.2.0

> **Status:** not published.

Version 1.2.0 keeps your settings when you move around the app, gives every system the same Wirl, and brings a security update for Linux. Please update.

### Changed

- **Chosen files are at the top of every section page**, with a list, Clear and Add, as Images already had.
- **Drop anything anywhere.** Files that belong to the open page are added; other types, folders and mixed groups go to the tools that open them.
- **Wirl looks the same on macOS, Windows and Linux.** The numbers under the actions are gone; the keys 1 to 6 still work.
- **The centre of the Mac's Wirl is new.** It shows the name of what you chose and explains the action under the pointer, and long text stays inside the circle.
- **History starts with its totals**, and files from the current session appear once.

### Fixed

- **Tools keep their settings.** Opening Settings, History or another tool and coming back reset the settings of most tools. Passwords are still forgotten when you leave for another tool.
- Verify a file and Extract GIF frames ignored dropped files.
- One damaged picture no longer stops a whole group from opening.
- On a Mac, a damaged HEIC photo could hold up a whole batch for good. It is now skipped with a message after a time limit.
- Scrolling to the end of About no longer moves the page behind it.
- A problem reported by an image tool no longer shows on the History page.

### Security

- Linux: another program on the same computer could cut Filewirl off from D-Bus or make it use a lot of memory (RUSTSEC-2026-0740 and 0741).

The [changelog](https://github.com/RohitPulamarasetty/filewirl/blob/main/CHANGELOG.md) has the full list.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-1.2.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_1.2.0_x64-setup.exe` | 64-bit Windows 11 |
| Linux | `Filewirl.Studio_1.2.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; the DEB and RPM need WebKitGTK 4.1 |

<!-- signing -->The signing status of each installer is written here when it is built.<!-- /signing --> You can check a download against `SHA256SUMS.txt` or with `gh attestation verify <file> -R RohitPulamarasetty/filewirl`.

If you have 0.9.0 or newer, Studio offers the update by itself on macOS, on Windows and with the AppImage.

### Good to know

- HEIC and phone video depend on your system. On Windows they need Microsoft's HEIF and HEVC extensions; on Linux, libheif and FFmpeg. See [media formats](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/media-formats.md).
- The drag gesture was tested with real file managers: File Explorer, Thunar, Nautilus, PCManFM-Qt and Dolphin under X11. Native Wayland windows hide a drag from other programs, so there Wirl opens from the file manager's menu.
- Windows, Linux and Intel Macs are tested automatically but not by hand. If you use one of those, a [quick test](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md) helps a lot.
- [Formats and limits](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/capability-matrix.md) has the rest.

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD). Its sources are attached as `media-engine-sources.tar.gz`, and all notices are under Settings, About.

Found a problem? [Report it](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose). Please don't attach private files.
