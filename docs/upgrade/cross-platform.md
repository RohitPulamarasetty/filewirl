# Cross-platform compatibility

Covers branch `upgrade/product-2`. "Not run" means no evidence, not an expected pass.

| Area | macOS arm64 | macOS Intel | Windows x64 | Linux x64 |
|---|---|---|---|---|
| Rust tests and clippy | passed | not run | not run | not run |
| Studio host tests | passed | not run | not run | not run |
| Packaged app, existing image and checksum workflows | passed (local ad-hoc bundle, `check-studio.py`) | not run | not run | not run |
| New screens against the real commands | passed (mock runtime, not a window) | not run | not run | not run |
| New screens in the packaged app | not run | not run | written, not run | written, not run |
| Install, upgrade, uninstall of this branch | not run | not run | not run | not run |

The earlier 1.0.0 release candidates have their own evidence in
[v1-audit-tracker.md](../v1-audit-tracker.md). It does not cover the work described here.

## Known platform differences

- HEIC saving needs macOS, or libheif installed on Windows and Linux.
- Media tools need the bundled media engine or an installed FFmpeg for some formats.
- On a Mac, MP4 is written by the system converter, so the Speed setting is not offered for MP4 output.
- With a media engine that has no H.264 decoder, converting H.264 to WebM is refused with a message,
  although the screen still offers WebM.
- macOS Wirl (Swift) does not yet suggest the new tools.
