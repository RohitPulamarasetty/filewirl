# Platform compatibility matrix

As of 14 December 2026, Filewirl 0.7.0 plus the audit changes on `main`.
Every cell says how it was checked. Four kinds of evidence are kept apart:

- **Real run**: executed on a real machine by this audit (a Mac, macOS 27.2.1, Apple silicon).
- **CI run**: executed by GitHub-hosted runners (real Windows Server and Ubuntu installs, Xcode macOS runners; Linux windows run under Xvfb). A runner is a virtual machine with a virtual display, not a person at a physical desktop.
- **Code and unit tests only**: compiled and unit-tested, not run on that system.
- **Not verified**: nothing was run.

No physical Windows or Linux computer has been used by anyone. No test used physical multi-monitor or high-DPI hardware.

| Area | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Engine and every 0.7.0 tool (sweep, damaged-input checks) | Real run, all of them with the media engine (`docs/tool-settings-verification.md`) | CI run, installed NSIS app | CI run, installed deb; AppImage and Fedora rpm in the install test |
| Per-setting verification (169 rows) | Real run | Not run (script is macOS-only so far) | Not run |
| Fuzzing (11,100 mutated inputs, 0 defects) | Real run, debug CLI | Not run | Not run |
| Published v0.7.0 artifacts: SHA-256, update signatures | Real run (all four platform signatures verify with the shipped key) | Checksum verified here; installer not run here | Checksum verified here; packages not run here |
| Published v0.7.0 app tests (`test-installed-app.py`) | Real run, 13/13 on the published DMG's binaries | CI run on the installed app | CI run |
| Studio interface | Browser contract with test doubles (Chromium); packaged app not launched by this audit | CI window test (WebView2) | CI window test (WebKitGTK under Xvfb) |
| Wirl ring UI | Browser contract; Swift host not launched in this audit | Studio-hosted ring, CI window test | Studio-hosted ring, CI window test |
| File-manager integration (Finder, Explorer, Send to, Linux managers) | Code and unit tests only | Code and unit tests only | Code and unit tests only |
| Tray and menu bar, drag and drop, notifications, multiple monitors, Wayland vs X11 | Not verified | Not verified | Not verified (Xvfb only) |
| In-app update | Staging, verification and install helper unit-tested; upgrade script run in CI | CI run (`Update upgrade`, windows-latest) | CI run (`Update upgrade`, ubuntu-22.04) |
| Installation commands | CI run | CI run | CI run on eight distribution jobs |
| Media: open engine formats (WebM, MKV, Opus, MP3, FLAC, WAV, Vorbis, MJPEG) | Real run, decode and encode measured separately | CI run | CI run |
| Media: H.264, HEVC, AAC | Through Apple's AVFoundation and converter, or an installed FFmpeg; the open engine has none (`docs/media-compatibility.md`) | Through Media Foundation in CI only; not hand-measured | Only with an installed FFmpeg; not measured |
| Signing | Ad-hoc only; Gatekeeper rejects the app until the user approves it (checked on the published DMG) | Unsigned; SmartScreen will warn | Unsigned |

## Limits that apply to every row

- A green CI job proves the scripted checks passed on that runner, not that a person can use the app there.
- Windows and Linux numbers in the other matrices are CI results unless marked "real run".
- Hardware acceleration was not measured on any platform.
