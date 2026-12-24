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
| Text in scans | Vision | Windows OCR, for the languages you have added | Tesseract |
| Wirl | Menu bar, Finder service, optional drag gesture | Explorer menu, Send to | Dolphin and Nautilus menus, launcher |

When something is missing, the tool says what it is and what to install. Windows 10, ARM Linux and Wayland are untested.

## macOS

The menu bar app stays running and Studio is a separate process that starts when you open it. Closing Studio's window ends it once any running job has finished. Quit Filewirl in the menu bar quits both.

Wirl can also open while you drag files, either whenever a drag starts or while Shift is held. This is off by default and still experimental. It watches mouse events only while enabled and never reads the clipboard or the keyboard.

Filewirl asks for access to Desktop, Documents and Downloads so it can save next to your files. It does not need Accessibility, Input Monitoring, Screen Recording or Full Disk Access.

Drags that carry file promises, or cloud files that aren't downloaded, don't trigger Wirl.

## Windows

The installer adds "Quick actions with Filewirl" to the Explorer context menu (under Show more options on Windows 11) and to Send to. The uninstaller removes both. Explorer limits context menu entries like this one to 100 files.

Closing the window leaves Filewirl in the tray. Quit from there.

## Linux

The DEB and RPM install a Dolphin service menu and a launcher action. Settings › Wirl and startup adds the menus for one account, which is how the AppImage gets them. If you move an AppImage, turn that switch off and on again.

The tray needs a desktop with a status notifier host. Without one, closing the window quits.

Under Wayland the compositor decides where the Wirl window appears.

## Launching with files

```sh
filewirl-studio --open photo.jpg report.pdf
filewirl-studio --wirl photo.jpg
```

`--open` accepts a tool id before the files, and `--` ends the options.
