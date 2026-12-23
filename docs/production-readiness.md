# Production readiness and regression results

> This is the 0.7.0 record. For 0.8.0 see [release readiness](upgrade/release-readiness.md).

14 December 2026. Filewirl stays a **pre-release**. This page is the honest
summary of whether it is ready to be called stable, built only from evidence
named in the other documents.

## Decision

Not ready for a stable (1.0) release. Reasons that need no code:

1. Downloads are unsigned or ad-hoc signed; macOS and Windows warn on first run, and the owner has no budget for certificates (`docs/signing.md`).
2. No physical Windows or Linux desktop has run the app; their results are GitHub runner results (`docs/platform-compatibility.md`).
3. H.264, HEVC and AAC are not in Filewirl's own engine: they come from macOS, Windows or an installed FFmpeg, so Linux without FFmpeg can't open phone video. Their patent position has not had legal review (`docs/media-compatibility.md`).

Technical state is good enough to keep shipping pre-releases.

## Regression results (what ran, where)

| Suite | Result | Where it ran |
| --- | --- | --- |
| `cargo test --workspace` | pass | CI on Ubuntu, Windows, macOS (PR checks) |
| Studio unit checks | pass | CI on Ubuntu and Windows |
| Studio window tests (WebView2, WebKitGTK under Xvfb) | pass on the merged UI PR | CI |
| Installed-app test | 13/13 | published v0.7.0 macOS binaries, run on a Mac; CI for Windows and Linux |
| Tool sweep | 72/72 tools, 61/61 damaged-input checks | Mac (real) and CI |
| Settings matrix | 169 rows: 162 verified, 5 fixed, 2 new verified, 0 failing | Mac only |
| Fuzzer | 11,100 runs, 0 crashes, hangs, panics, leftover output or modified inputs | Mac, debug build |
| Updater tests | 21 pass including key rotation and revocation | Mac and CI |
| Release scripts and security config | pass | Mac and CI |
| Website checks, Playwright, axe, Lighthouse | pass; Lighthouse 94-100 on the live site | Mac (Chromium) |
| Media audit | decode and encode measured separately on macOS | Mac |

## Security and privacy summary

Details in `docs/security-audit.md`. Since the earlier audit: archive
extraction stops before a drive is filled (S-13, fixed); the update key can be
rotated and revoked (S-11, fixed, procedure in `docs/updates.md`); GitHub
protections are enabled (alerts, Dependabot security updates, private reports,
push protection, SHA-pinned Actions, no force-push on `main`, immutable release
tags). Not done: packet capture, an external penetration test, fuzzing of the
media decoders, and Windows and Linux updater paths on real machines. The only
network use in the app is the optional update check; this is enforced by a
dependency ban in CI and was read in code, not captured on the wire.

## Open items that need the owner or an outside party

- Code-signing and notarization credentials (paid for Apple; Windows via SignPath Foundation application).
- Google Analytics and Search Console values.
- Hands-on tests on physical Windows and Linux computers, multiple monitors, high-DPI screens and file managers.
- Legal review: codec patents, LGPL replaceability inside signed bundles, trademark.

## Release decision

See `CHANGELOG.md`. The audit changes since 0.7.0 are fixes (archive limit,
updater keyring, AAC delay and sample rate, data-convert and PDF setting bugs,
Wirl single-action label, website layout shift) plus small additive settings, so
the next version is a compatible release.
