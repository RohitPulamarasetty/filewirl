# Release readiness: 0.8.0

22 December 2026. **Decision by the owner: release without Apple notarization
or a Windows certificate, and say so everywhere.** The other gates still have
to pass on the commit that is built.

## Gates

| Gate | State | Evidence |
| --- | --- | --- |
| Version is 0.8.0 everywhere | Pass | `scripts/version.py`, rehearsed by `scripts/simulate-release.py` |
| Rust tests | Pass | 531 engine and command line, 118 Studio, on a Mac |
| Real files through every tool | Pass on a Mac | See below |
| Interface checks | Pass in Chromium; toasts, tablet and layout also in Firefox and WebKit | `scripts/run-ui-checks.sh`. The app's native side is a stand-in there |
| Packaged macOS app | Pass, Apple silicon | `test-installed-app.py`, 13 of 13 |
| macOS Developer ID signature and notarization | **Not met, accepted by the owner** | No budget for an Apple membership; the app is ad-hoc signed |
| Windows Authenticode signature | **Not met, accepted by the owner** | No certificate; SignPath Foundation is the free route |
| Windows and Linux packages | See the pull request's checks | GitHub runners, not physical desktops |
| Website | Ready, not deployed | Lists the 15 new tools as upcoming until 0.8.0 is published |

The signing steps are built and tested up to the point where a certificate is
needed; [signing](../signing.md) lists the secrets to add.

## Real-file results (macOS, Apple silicon, optimised engine)

| Check | Result |
| --- | --- |
| Every tool, repeated and locked outputs | 97 commands, 0 problems |
| Settings | 51 of 51 |
| Tool and format matrix | 266 passed, 0 failed, 19 had no test file |
| Setting-by-setting matrix | 215 verified, 0 failed, 4 unverified of 219 |
| Large inputs, memory and cancelling | 93 cases, 0 problems |
| Damaged inputs | 2,220 runs, 0 crashes, hangs or leftovers |

The 19 without a test file are mostly `.xls` and `.xlsb` reading.

A damaged AVIF can stop the AV1 decoder in a development build. The decoder
runs in its own process (`crates/core/src/isolate.rs`), so the job reports a
damaged picture and carries on. The optimised engine did not stop on any of
the 548 damaged AVIFs tried on it.

## Checked in the real macOS window

Opening mixed files from Finder's open command, grouping by kind, converting
two photos with exact pixels and untouched originals, and opening a folder that
holds a locked folder and a link loop.

## Not checked by hand

- File choosers, drag and drop, notifications, live theme switching and the
  Wirl ring in a real window on any system.
- Any physical Windows or Linux computer, Wayland, or several monitors.
- Installing a signed and notarized DMG: none exists.

## Known limits

- Signatures are visual, not certificate signatures; signature validation,
  PDF/A, OCR and burned-in subtitles are not built
  ([deferred tools](deferred-tools.md)).
- Redaction removes marked areas only; the same words elsewhere stay.

## For the owner

1. Send the SignPath Foundation application; [signing](../signing.md) lists what
   follows if it is accepted.
2. An Apple Developer ID, if there is ever a budget for one.
3. Publishing 0.8.0 updates the website, README and install commands
   (`website-release-sync.yml`).
