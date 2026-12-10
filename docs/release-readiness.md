# Release readiness

State at version 0.4.1 (public preview). Nothing here authorises a release, tag or public
installer. "Open" means not done or not verified; passing CI or launching is not
counted as functional verification. Details: [signing](signing.md),
[updates](updates.md), [cross-platform](cross-platform.md),
[Wirl](wirl-platforms.md), [media engine](../assets/licenses/MEDIA-ENGINE.md).

| Area | State | Still needed |
| --- | --- | --- |
| Tool completeness | 72 tools; all pass the packaged macOS engine sweep ([matrix](verification-matrix.md)) | Windows and Linux sweep results; every setting and format; extra barcode types and animated WebP/APNG editing are not built |
| Settings | Named presets and one Advanced section | Resampling choice not offered; split-image, combine, GIF-frame and checksum workspaces not reviewed |
| Previews | Images, PDF pages, documents, slides, tables, text, data, audio, video, archive tree | Word and PowerPoint previews are approximate; new previews not yet seen in a packaged window |
| Wirl, macOS | Six fixed positions, hand-off to a named tool | Finder drag, multiple displays, permissions and hand-off by hand |
| Wirl, Windows and Linux | Implemented; unit and browser tested | Never run on either system: window, placement, file-manager menus, single instance |
| Tray, Windows and Linux | Implemented, unreleased; compiled by CI | Never seen on a real desktop: icon, menu, close-to-tray, fallback without a tray |
| Notifications | Windows, Linux and macOS Studio, with preferences | Not observed on a desktop; the macOS menu-bar Wirl uses its own status panel |
| macOS | Universal DMG built by CI from the released commit; packaged engine sweep 13/13 (open-formats profile) on Apple silicon; native Studio IPC, cancel and close checks pass; idle 169 MB including web view helpers, 0.1 % CPU, cold start 2.7 s, warm 0.9 s (Apple M3, 8 GB) | The in-app update dialog by hand; Wirl by hand; Intel hardware |
| Windows x64 | CI install, processing, uninstall and update upgrade passed | Anything in a real window |
| Linux x64 | CI deb, AppImage, rpm processing and AppImage upgrade passed | GNOME, KDE, X11, Wayland by hand |
| Updates | Feed and signatures for 0.4.1 verified against the committed key; tampered archive, wrong version and wrong platform refused; Windows and Linux AppImage upgrades passed on CI with throwaway keys | macOS in-app upgrade from an installed 0.3.1 by hand; real-signing-key upgrade on Windows and Linux |
| Performance | One Apple M3, 8 GB | 2-core, 4 GB hardware; large files; low disk and memory |
| Security | `cargo audit`: no vulnerabilities; warnings for unmaintained crates (paste, rustybuzz, ttf-parser, unsafe-libyaml, chrono, zvariant, zbus_names), unsound heapless 0.8 and yanked serde 1.0.229 (transitive, tracked); npm audit clean | Upgrading those crates when upstreams allow |
| Accessibility | Automated checks | VoiceOver, Narrator, Orca; 75 to 200 % zoom in packaged apps |
| Signing | Ad-hoc macOS; Windows and Linux unsigned | See [signing](signing.md) |
| Licensing | Apache-2.0 with notices; extended-engine installers go to draft releases only | Media redistribution and patent decision |
| Website | Pages, downloads.json, install script and all five download links verified live for 0.4.1; browser, accessibility and discovery checks pass | Screenshots are from the 0.3.0 packaged app; re-capture at 100 % scale, light and dark |

## Owner actions

1. Install the preview builds and check Studio and Wirl by hand, on all three systems.
2. Decide whether release builds include the media engine, and which profile.
3. Decide on Apple Developer Program enrolment (USD 99 a year) and final bundle identifiers.
4. Generate and keep the update signing key ([signing](signing.md)).
5. Delete older workflow artifacts that contain the extended media engine, if they should not stay public.

v1.0.0 is not ready: items 1 to 4 and the unverified rows above block it.

