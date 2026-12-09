# v1.0.0 release readiness

State on 8 December 2026, version 0.2.0. Nothing here authorises a release, tag or public
installer. "Open" means not done or not verified; passing CI or launching is not
counted as functional verification. Details: [signing](signing.md),
[updates](updates.md), [cross-platform](cross-platform.md),
[Wirl](wirl-platforms.md), [media engine](../assets/licenses/MEDIA-ENGINE.md).

| Area | State | Still needed |
| --- | --- | --- |
| Tool completeness | 72 tools; all pass the packaged macOS engine sweep ([matrix](verification-matrix.md)) | Windows and Linux sweep results; every setting and format; extra barcode types and animated WebP/APNG editing are not built |
| Settings | Named presets and one Advanced section | Resampling choice not offered; split-image, combine, GIF-frame and checksum workspaces not reviewed |
| Previews | Images, PDF pages, tables, text, data, audio, video, archive tree | No page preview for documents or slides; no watermark or page-number preview |
| Wirl, macOS | Six fixed positions, hand-off to a named tool | Finder drag, multiple displays, permissions and hand-off by hand |
| Wirl, Windows and Linux | Implemented; unit and browser tested | Never run on either system: window, placement, file-manager menus, single instance |
| Notifications | Windows, Linux and macOS Studio, with preferences | Not observed on a desktop; the macOS menu-bar Wirl uses its own status panel |
| macOS | Universal DMG built locally; engine tested; idle 132 MB, cold start 2.3 s; two-image conversion run in the Studio window | The other tools in the Studio window; Wirl by hand; Intel hardware |
| Windows x64 | CI install, processing, uninstall and update upgrade passed | Anything in a real window |
| Linux x64 | CI deb, AppImage, rpm processing and AppImage upgrade passed | GNOME, KDE, X11, Wayland by hand |
| Updates | Upgrade between packaged builds passed on CI with throwaway keys | macOS upgrade between packaged builds; real signing key |
| Performance | One Apple M3, 8 GB | 2-core, 4 GB hardware; large files; low disk and memory |
| Security | serde_json advisories fixed; npm audit clean; FFmpeg 8.1.4 is latest on its branch | Unmaintained transitive crates (paste, rustybuzz, ttf-parser, unsafe-libyaml, chrono, zvariant, zbus_names); unsound heapless 0.8 |
| Accessibility | Automated checks | VoiceOver, Narrator, Orca; 75 to 200 % zoom in packaged apps |
| Signing | Ad-hoc macOS; Windows and Linux unsigned | See [signing](signing.md) |
| Licensing | Apache-2.0 with notices; extended-engine installers go to draft releases only | Media redistribution and patent decision |
| Website | Platform status and catalogue updated | New native screenshots at 100 % scale, light and dark; social image still lists all three platforms under "Download" |

## Owner actions

1. Install the internal builds and check Studio and Wirl by hand, on all three systems.
2. Decide whether release builds include the media engine, and which profile.
3. Decide on Apple Developer Program enrolment (USD 99 a year) and final bundle identifiers.
4. Generate and keep the update signing key ([signing](signing.md)).
5. Delete older workflow artifacts that contain the extended media engine, if they should not stay public.

v1.0.0 is not ready: items 1 to 4 and the unverified rows above block it.
