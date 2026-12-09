# Known issues and fixes

A short running record. Each line says what was wrong, where it was found, and
what happened to it. Newest first. the next version collects fixes until tester feedback is in.

## Fixed in 0.3.1

| Issue | Found in | Fix |
| --- | --- | --- |
| macOS menu-bar About box said "Development build 0.1.0" and "distribution signing are in progress" | 0.3.0 | The version is read from the app bundle (stamped from `VERSION`), and the text describes the app as it is. |
| The disk image gave no hint what to do when macOS says it cannot verify the app | 0.3.0 | The DMG window now shows where to drag the app and the Open Anyway steps (`scripts/make-dmg-background.py`, laid out with dmgbuild in `scripts/package-macos.py`; falls back to the plain image if dmgbuild is unavailable). |
| Menu-bar icon was faint and hard to see | 0.3.0 | The silver mark's shading made most of it translucent. The template is now a solid white mark (`scripts/build-menubar-glyph.py`). |
| "WebP compression" label touched its dropdown in a narrow settings panel | 0.3.0 | Label and dropdown rows now wrap, so the dropdown moves under the label when both do not fit. |

## Open in 0.3.1, waiting for real-world reports

| Area | What is not yet known |
| --- | --- |
| Wirl on Windows and Linux | Opening from the Explorer menu, Send to, Dolphin and Nautilus; multi-monitor placement; drag and drop. Browser and packaged-worker checks pass; no hand testing on real desktops yet. |
| Notifications | Preferences are saved and tested; whether they appear on screen on each system is untested. |
| In-app updates | The 0.3.1 feed and signatures verify with the shipped key, and tampered archives are refused (see below). The in-app update dialog itself, 0.3.0 to 0.3.1 on a real desktop, has not been clicked through; CI upgrade tests passed for Windows and Linux with throwaway keys. |
| Windows 10, Linux ARM, Wayland | Untested. |
| Version label | Studio shows "Development build · 0.3.1" in the sidebar for preview builds; this is intended until a stable release. |

## Checking an update feed before release

`cargo test production_release -- --ignored` in `apps/studio/src-tauri`,
with `FILEWIRL_RELEASE_DIR` and `FILEWIRL_RELEASE_VERSION` set, runs Studio's own
feed parser and signature check with the shipped key over a release's downloaded
`latest.json` and archives. It also confirms a tampered archive and a wrong
version or platform are refused.
