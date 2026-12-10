# Known issues and fixes

A short running record. Each line says what was wrong, where it was found, and
what happened to it. Newest first. The next version collects fixes until tester feedback is in.

## Fixed, not yet released

| Issue | Found in | Fix |
| --- | --- | --- |
| Windows and Linux installers omitted three third-party notice files | 0.3.0 to 0.4.1 | Added to both installers, with a test. |
| Creating an archive from a folder flattened its layout | 0.4.1 | Folders keep their structure. |
| The table editor could drop columns beyond those in the preview | 0.4.1 | Only columns that were removed are dropped. |
| Unpacked files lost the "downloaded from the internet" mark | 0.4.1 | The archive's mark is carried to what comes out of it. |
| Image tools asked to "release" files when nothing was being dragged | 0.4.1 | One upload screen for every tool. |
| macOS menu bar app stayed on the old version after an update | 0.4.1 | It is restarted by the update. |

## Fixed in 0.4.1

| Issue | Found in | Fix |
| --- | --- | --- |
| Converting documents dropped their pictures without saying so | 0.4.0 | Pictures are carried into PDF, Word, ODT, RTF and HTML; the ones that can't be drawn are counted in a notice. |
| Word style lists, text boxes and form fields were lost; OpenDocument list kinds were swapped; merged cells shifted columns | 0.4.0 | All are read from the document's own definitions. |
| PDF to Word or text gave one word per line, and nothing usable from rotated pages | 0.4.0 | Text is rebuilt in lines, in reading order. |
| 5.1 surround audio could not be saved as AAC or M4A | 0.4.0 | The result is checked correctly. |
| YAML `<<` merge keys were written out as they were | 0.4.0 | They are applied. |
| Files opened from Finder were ignored on some screens | 0.4.0 | They are taken to the matching tools. |
| Video conversion offered formats it could not make from the chosen file | 0.4.0 | Only possible formats are offered. |
| macOS: video previews were black until played | 0.4.0 | The first frame is shown. |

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

## Open in 0.4.1, waiting for real-world reports

| Area | What is not yet known |
| --- | --- |
| Wirl on Windows and Linux | Opening from the Explorer menu, Send to, Dolphin and Nautilus; multi-monitor placement; drag and drop. Browser and packaged-worker checks pass; no hand testing on real desktops yet. |
| Notifications | Preferences are saved and tested; whether they appear on screen on each system is untested. |
| In-app updates | CI upgrade tests pass for Windows and Linux with throwaway keys. The update dialog has not been clicked through on a real desktop. |
| macOS setup fixes | **Ask Again** for folders and start at login are not yet confirmed on an installed app. |
| Windows 10, Linux ARM, Wayland | Untested. |
| Version label | Studio shows "Development build · 0.4.1" in the sidebar for preview builds; this is intended until a stable release. |

## Checking an update feed before release

`cargo test production_release -- --ignored` in `apps/studio/src-tauri`,
with `FILEWIRL_RELEASE_DIR` and `FILEWIRL_RELEASE_VERSION` set, runs Studio's own
feed parser and signature check with the shipped key over a release's downloaded
`latest.json` and archives. It also confirms a tampered archive and a wrong
version or platform are refused.
