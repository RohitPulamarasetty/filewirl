# v1.0.0 release readiness

State on 8 December 2026. Nothing here authorises a release, tag or public
installer. "Open" means not done or not verified; passing CI or launching is not
counted as functional verification. Details: [signing](signing.md),
[updates](updates.md), [cross-platform](cross-platform.md),
[Wirl](wirl-platforms.md), [media engine](../assets/licenses/MEDIA-ENGINE.md).

| Area | State | Still needed |
| --- | --- | --- |
| Tool completeness | Image, PDF, document, spreadsheet, data, archive, audio, video and file tools exist; availability differs by platform and media engine | A tool-by-tool pass in the packaged app; decide what ships without the media engine |
| Settings | Named presets and one Advanced section in review (PR #82) | Resampling choice is not offered; split-image, combine, GIF-frame and checksum workspaces not reviewed |
| Previews | Images, PDF pages, tables, audio and video; text and data in PR #82 | No page preview for documents or slides; no watermark or page-number preview; no archive tree or selective extraction |
| Wirl, macOS | Six fixed positions in review (PR #83, stacked on #81) | Physical Finder drag, multiple displays, permissions and Studio handoff by hand; actions needing settings cannot open a specific Studio tool |
| Wirl, Windows and Linux | Not implemented | Decide whether 1.0 ships without it |
| macOS | Local builds and CI | Apple silicon and Intel acceptance of an installed, signed build |
| Windows x64 | Installed engine passed 14 of 14 checks on CI | Anything in Studio's window: choosers, drag and drop, scaling, notifications |
| Linux x64 | deb, AppImage and rpm engines passed 13 of 13 on CI | Studio window on GNOME and KDE, X11 and Wayland |
| Installation | Windows and deb install and uninstall smoke-tested | macOS DMG; clean-account install on every platform |
| Updates | Exercised on CI with test keys only | Real signing key; universal macOS archive; first signed update |
| Performance | One Apple M3, 8 GB: idle about 134 MB, start about 2.9 s | 2-core, 4 GB hardware; large-file peak memory; low disk and low memory |
| Output integrity | Staged, validated, no-clobber writes; originals checked unchanged by the installed-app test | Low-storage and power-loss behaviour |
| Security | Offline processing; hostile-archive limits; opaque file ids in Studio | Review of 1.0 changes; dependency and FFmpeg advisory check at release time |
| Accessibility | Automated scan of image and PDF flows at three widths, light and dark | VoiceOver, Narrator and Orca by hand; 75–200 % zoom in packaged apps |
| Signing | Ad-hoc macOS previews; Windows and Linux unsigned | Update key; Apple Developer decision; SignPath; Linux GPG key; final bundle identifiers |
| Licensing | Apache-2.0 with bundled notices | Media-engine redistribution and patent decision; ship LGPL sources and notices if bundled |
| Website | Unchanged | New screenshots at 100 % scale once the interface settles; catalogue checked against the release build |

## Owner decisions

1. Whether release builds include the media engine, and which profile.
2. Apple Developer Program enrolment and the final bundle identifiers.
3. Generating and keeping the update signing key.
4. Whether Windows and Linux ship in 1.0 without Wirl.
