# Platforms

The engine is the same everywhere. What differs is where some codecs come from and how Filewirl joins the desktop.

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Supported | 13 or later, Apple silicon and Intel | 11, x64 | x86-64 with WebKitGTK 4.1 |
| Packages | Universal DMG | NSIS installer, per user | AppImage, DEB, RPM |
| In-app updates | Yes | Yes | AppImage only. DEB and RPM are told about new versions |
| HEIC | ImageIO | Windows' codec, with Microsoft's HEIF Image Extensions and HEVC Video Extensions | libheif with an HEVC plugin |
| H.264 and HEVC video | AVFoundation and `avconvert` | Media Foundation. HEVC needs Microsoft's extension | An installed FFmpeg |
| AAC output | `afconvert` | Media Foundation | An installed FFmpeg |
| Text in scans | Vision | Windows OCR, for the languages you have added | Included, for English. An installed Tesseract adds its languages |
| Wirl | Menu bar, Finder service, optional drag gesture | Shift and drag, Explorer menu, Send to | Shift and drag (X11), Dolphin and Nautilus menus, launcher |

When something is missing, the tool says what it is and what to install.

## Requirements

| | Supported | Expected to work, not tested | Not supported |
| --- | --- | --- | --- |
| macOS | 13 or later, Apple silicon and Intel. Intel is tested only by automated runs | | 12 and older |
| Windows | 11, x64 | 10, x64 | 32-bit, 8.1 and older |
| Linux | x86-64 with glibc 2.35 and WebKitGTK 4.1: Ubuntu 22.04, Debian 12, or newer | Other distributions with both, native Wayland windows | ARM packages, musl distributions such as Alpine |

The Mac versions come from the programs themselves, which are built for macOS 13. The Linux version is what the packaged programs ask of the C library.

Every tool also passes its check in an Ubuntu 22.04 container limited to two processor cores and 2 GB of memory. That covers the engine, not Studio's window, and small files. Joining or converting long videos, and saving very large pictures (80 megapixels) as AVIF, need more.

## macOS

The menu bar app stays running and Studio is a separate process that starts when you open it. Closing Studio's window ends it once any running job has finished. Quit Filewirl in the menu bar quits both.

Wirl can also open while you drag files, either whenever a drag starts or while Shift is held. This is off by default. It watches mouse events only while enabled and never reads the clipboard or the keyboard.

Filewirl asks for access to Desktop, Documents and Downloads so it can save next to your files. It does not need Accessibility, Input Monitoring, Screen Recording or Full Disk Access.

Drags that carry file promises, or cloud files that aren't downloaded, don't trigger Wirl.

## Windows

The installer adds "Quick actions with Filewirl" to the Explorer context menu (under Show more options on Windows 11) and to Send to. The uninstaller removes both. Explorer limits context menu entries like this one to 100 files.

Hold Shift while you drag files to open Wirl at the pointer. Settings › Wirl and startup changes this. Filewirl has to be running, in the tray or open. It watches for a drag only while this is on, never reads the keyboard beyond the Shift key, and does not see drags from programs that run as administrator.

Closing the window leaves Filewirl in the tray. Quit from there.

## Linux

The DEB and RPM install a Dolphin service menu and a launcher action. Settings › Wirl and startup adds the menus for one account, which is how the AppImage gets them. If you move an AppImage, turn that switch off and on again.

The tray needs a desktop with a status notifier host. Without one, closing the window quits, unless *Start when I sign in* is on: then Filewirl keeps waiting for drags, and opening it again brings the window back. To quit it there, turn that off and close the window.

Holding Shift while you drag files opens Wirl on X11, tested with Thunar, Nautilus, PCManFM-Qt and Dolphin. A Wayland desktop shows other programs only the drags of X11 windows, so most drags there cannot open Wirl. Use the file manager's menu instead; Settings says so.

Previews play through the system's GStreamer, which the DEB and RPM bring with WebKitGTK. The AppImage contains no GStreamer plugins and uses the installed ones, so where they are missing or don't match, it shows still frames of a video and no sound. Processing never depends on GStreamer. Files over 256 MB also show still frames.

Under Wayland the compositor also decides where the Wirl window appears.

## Launching with files

```sh
filewirl-studio --open photo.jpg report.pdf
filewirl-studio --wirl photo.jpg
```

`--open` accepts a tool id before the files, and `--` ends the options.
