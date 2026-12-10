# Known issues and fixes

A short running record. Each line says what was wrong, where it was found, and
what happened to it. Newest first. the next version collects fixes until tester feedback is in.

## Fixed in 0.4.0

| Issue | Found in | Fix |
| --- | --- | --- |
| Extract PDF text, Crop PDF, Convert and Combine documents and Extract media could not choose PDF files | 0.3.1 | Each tool's chooser offers exactly the formats the engine reads for it. |
| Documents and slides were previewed as plain text, if at all | 0.3.1 | PDF pages, Word pages and PowerPoint slides are drawn. Word and PowerPoint previews are approximate. |
| macOS: MP4, MOV and M4V conversion from Studio always failed | 0.3.1 | Settings the system converter cannot apply are no longer sent to it. |
| QuickTime (MOV) movies were read as having no picture | 0.3.1 | The QuickTime data handler no longer hides the video track. |
| Editing tags of Opus audio in an `.ogg` file was rejected | 0.3.1 | The result is checked with the media engine. |
| macOS setup showed folders as not allowed although System Settings showed them on | 0.3.1 | macOS ties permission to the exact build. **Ask Again** clears Filewirl's own entry and brings back the system prompt (not yet confirmed on an installed app). |

## Fixed in 0.3.1

| Issue | Found in | Fix |
| --- | --- | --- |
| macOS menu-bar About box said "Development build 0.1.0" and "distribution signing are in progress" | 0.3.0 | The version is read from the app bundle (stamped from `VERSION`), and the text describes the app as it is. |
| The disk image gave no hint what to do when macOS says it cannot verify the app | 0.3.0 | The DMG window now shows where to drag the app and the Open Anyway steps (`scripts/make-dmg-background.py`, laid out with dmgbuild in `scripts/package-macos.py`; falls back to the plain image if dmgbuild is unavailable). |
| Menu-bar icon was faint and hard to see | 0.3.0 | The silver mark's shading made most of it translucent. The template is now a solid white mark (`scripts/build-menubar-glyph.py`). |
| "WebP compression" label touched its dropdown in a narrow settings panel | 0.3.0 | Label and dropdown rows now wrap, so the dropdown moves under the label when both do not fit. |

## Open in 0.4.0, waiting for real-world reports

| Area | What is not yet known |
| --- | --- |
| Wirl on Windows and Linux | Opening from the Explorer menu, Send to, Dolphin and Nautilus; multi-monitor placement; drag and drop. Browser and packaged-worker checks pass; no hand testing on real desktops yet. |
| Notifications | Preferences are saved and tested; whether they appear on screen on each system is untested. |
| In-app updates | CI upgrade tests pass for Windows and Linux with throwaway keys. The update dialog has not been clicked through on a real desktop. |
| New previews and setup fixes | Tested in a browser harness and by automated tests; not yet seen in the packaged app window. |
| Windows 10, Linux ARM, Wayland | Untested. |
| Version label | Studio shows "Development build · 0.4.0" in the sidebar for preview builds; this is intended until a stable release. |

## Checking an update feed before release

`cargo test production_release -- --ignored` in `apps/studio/src-tauri`,
with `FILEWIRL_RELEASE_DIR` and `FILEWIRL_RELEASE_VERSION` set, runs Studio's own
feed parser and signature check with the shipped key over a release's downloaded
`latest.json` and archives. It also confirms a tampered archive and a wrong
version or platform are refused.
