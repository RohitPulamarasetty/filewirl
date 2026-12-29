> **Status:** not published.

## Filewirl 1.1.1

Version 1.1.1 corrects four problems found when the published 1.1.0 was tested again on fresh computers. Please update.

### Fixed

- On Linux desktops that use Wayland, Wirl opened from the file menu could stay invisible.
- On Windows 11, a silent uninstall while Filewirl was open for the first time could stop halfway and leave the app installed.
- On the Mac, **Compress…** in Wirl could refuse an ordinary phone photo with the limit it offered first. It now offers 1 MB and may make the picture smaller to reach it.
- Studio's Home page kept the processor busy while nothing was happening on computers without a graphics card. Its background no longer moves.

The [changelog](https://github.com/RohitPulamarasetty/filewirl/blob/main/CHANGELOG.md) has the full list.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-1.1.1-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_1.1.1_x64-setup.exe` | 64-bit Windows 11 |
| Linux | `Filewirl.Studio_1.1.1_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; the DEB and RPM need WebKitGTK 4.1 |

<!-- signing -->The signing status of each installer is written here when it is built.<!-- /signing --> You can check a download against `SHA256SUMS.txt` or with `gh attestation verify <file> -R RohitPulamarasetty/filewirl`.

If you have 0.9.0 or newer, Studio offers the update by itself on macOS, on Windows and with the AppImage.

### Good to know

- HEIC and phone video depend on your system. On Windows they need Microsoft's HEIF and HEVC extensions; on Linux, libheif and FFmpeg. See [media formats](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/media-formats.md).
- The drag gesture was tested with real file managers: File Explorer, Thunar, Nautilus, PCManFM-Qt and Dolphin under X11. Native Wayland windows hide a drag from other programs, so there Wirl opens from the file manager's menu.
- Windows, Linux and Intel Macs are tested automatically but not by hand. If you use one of those, a [quick test](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md) helps a lot.
- [Formats and limits](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/capability-matrix.md) has the rest.

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD). Its sources are attached as `media-engine-sources.tar.gz`, and all notices are under Settings, About.

Found a problem? [Report it](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose). Please don't attach private files.
