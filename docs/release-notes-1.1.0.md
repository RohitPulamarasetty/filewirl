> **Status:** not published.

## Filewirl 1.1.0

Version 1.1.0 adds a page viewer to the PDF tools, a better search and a guide for every tool. It brings Wirl's drag gesture to Windows and Linux, and corrects what a check of every tool in 1.0.0 found. If you have 1.0.0, please update.

### New

- PDF tools show every page, however long the document is, with zoom, thumbnails and go to page.
- Compare an edited picture with its original at actual pixels, with a divider you can drag.
- Search finds the right tool when you misspell a word or run two together.
- Every tool has a **Guide** button that opens its page on filewirl.app, with an example and fixes for common problems.
- On Linux, reading text in scans works without installing anything, for English.
- On Windows and Linux, hold Shift while you drag files and Wirl opens at the pointer. Drop the files on an action. You can turn this off, or have it for every drag, in Settings, Wirl and startup.

### Better

- Trimming video and sound happens on the timeline itself. Drag its two ends, or move them with the arrow keys one picture at a time.
- Compress PDF makes smaller files without touching the pictures. If a PDF is already compact it says so and saves nothing.
- Charts and screenshots in a PDF stay sharp when you compress it.
- Tool cards have the same height and larger text on every page.
- HEIC can be chosen for saving on Windows and Linux when the computer has the codec.

### Fixed

- Settings could not be opened again after closing its panel.
- **More tools** in Wirl opened the tool you used last. It now shows the tools that fit the files you chose.
- Wirl no longer offers to save the sound of a video that has none, and offers the GIF tools for an animated GIF.
- The crop box can be made small, stays where you put it and keeps its settings.
- Contact sheets show file names in every script. Arabic, Hindi, Japanese and others came out as rows of one symbol.
- Archives no longer leave files out without saying so.
- A copy of a password-protected PDF opens without a password. The result now tells you.
- Trimming reaches the very end of a recording, and screen recordings whose frame rate changes keep every frame when saved as WebM, or as MP4 on the Mac.
- When only one of a video's sound tracks is kept, the result says so.
- On Windows, an MP4 keeps to the quality or bitrate you choose if FFmpeg is installed. If it isn't, and Windows' own encoder can't go that low, the result says so.
- On Windows, M4A at 64 kbps no longer fails. Windows' AAC encoder starts at 96 kbps, and only the bitrates it has are offered. M4A and AAC files saved there were always 48 kHz stereo; mono and 44.1 kHz are kept now.
- HE-AAC sound keeps its high tones and its stereo. Where nothing on the computer can read all of it, Filewirl says so instead of saving half.
- In *Blur and redact*, *Redact PDF* and *Sign and add to PDF*, a new area or mark goes beside the last one instead of exactly on top of it.
- The spreadsheet editor keeps renamed and hidden columns after the first save.
- Choosing another sheet in *Edit a table* asks before it drops your changes.
- A tool opened right after Filewirl starts stays open, with the files chosen in it.
- A preview of edits that was interrupted is made again by itself.
- Quick presses of ⌘+ and ⌘− (Ctrl on Windows and Linux) all count.
- Reset works in every tool, before and after a run. It puts back every setting, including where files are saved, keeps your files and says when it is done. In many tools it disappeared, scrolled out of sight or left settings behind.
- *Edit a table* can save again after Reset in a workbook with several sheets.
- A PDF opens at once while another Filewirl window is busy converting. It used to wait for that job to end.
- *Audio tags* saves comments in MP3, FLAC, Ogg and Opus files and composers in M4A files. It used to refuse them.
- On Linux, videos and recordings play in the window. Before, there were only still frames and no sound.
- In a narrow window, a finished result comes into view instead of staying in the closed settings panel.
- One damaged file no longer stops the rest of a batch. The result names it and says why.
- Cancel says what happened in the same plain words everywhere, and no longer looks like an error.
- History, preferences and temporary files: failed changes are reported, and a running job keeps its files.

The [changelog](https://github.com/RohitPulamarasetty/filewirl/blob/main/CHANGELOG.md) has the full list.

### Download

| System | File | Needs |
| --- | --- | --- |
| macOS | `Filewirl-1.1.0-macos-universal.dmg` | macOS 13 or later, Apple silicon or Intel |
| Windows | `Filewirl.Studio_1.1.0_x64-setup.exe` | 64-bit Windows 11 |
| Linux | `Filewirl.Studio_1.1.0_amd64.AppImage`, `.deb` or `.rpm` | 64-bit x86; the DEB and RPM need WebKitGTK 4.1 |

<!-- signing -->The signing status of each installer is written here when it is built.<!-- /signing --> You can check a download against `SHA256SUMS.txt` or with `gh attestation verify <file> -R RohitPulamarasetty/filewirl`.

If you have 0.9.0 or 1.0.0, Studio offers the update by itself on macOS, on Windows and with the AppImage.

### Good to know

- HEIC and phone video depend on your system. On Windows they need Microsoft's HEIF and HEVC extensions; on Linux, libheif and FFmpeg. See [media formats](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/media-formats.md).
- The drag gesture was tested with real file managers: File Explorer, Thunar, Nautilus, PCManFM-Qt and Dolphin under X11. Native Wayland windows hide a drag from other programs, so there Wirl opens from the file manager's menu.
- Windows, Linux and Intel Macs are tested automatically but not by hand. If you use one of those, a [quick test](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/testing-guide.md) helps a lot.
- [Formats and limits](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/capability-matrix.md) has the rest.

Filewirl is Apache-2.0. The media engine is a separate program built from FFmpeg 8.1.4 (LGPL), LAME 3.100 (LGPL), Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD). Its sources are attached as `media-engine-sources.tar.gz`, and all notices are under Settings, About.

Found a problem? [Report it](https://github.com/RohitPulamarasetty/filewirl/issues/new/choose). Please don't attach private files.
