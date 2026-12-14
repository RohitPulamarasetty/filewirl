# v1.0 audit tracker

The single place that says what is verified, where, and what is open. A gate is
"verified" only when a named test ran in the named environment and its output
is kept or reproducible. Green CI alone is not evidence for a gate.

Release path: internal release candidates `v1.0.0-rc.N` (draft or prerelease
assets, never promoted to "latest"). v0.7.0 stays the public release until every
gate below is verified. Published v0.7.0 artifacts are never replaced.

Environment labels: **CI-native** (GitHub runner of that OS), **container**
(Docker on the Mac, Linux aarch64), **VM** (virtualised guest), **host**
(the author's Mac, Apple Silicon, physical), **simulated** (browser with test
doubles). A container run is never evidence for a graphical desktop.

Last updated: 2026-12-14. Base: `main` at `e64954e` (v0.7.0 published).

## Environments available (free)

| Environment | State | Notes |
|---|---|---|
| macOS 26 arm64, physical | available | 8 GB RAM, 140 GB free |
| Docker via Colima, Linux aarch64 | running | 4 CPU, 4 GB. Not x86_64 |
| GitHub Actions ubuntu, windows, macos | available | already used by core, studio, desktop-packages |
| QEMU / UTM VMs | not installed | to be evaluated; Windows x64 cannot run at useful speed on Apple Silicon |

## Gates

Status values: `open`, `in progress`, `verified (env)`, `blocked (reason)`.

| # | Gate | Status | Evidence / next step |
|---|---|---|---|
| G1 | Every existing tool preserved (72 in `toolRegistry.json`) | verified (host) | `sweep-all-tools.py` 72/72 on host. Registry count check to be added to CI |
| G2 | Every advertised tool works on Windows, macOS, Linux | in progress | host done for macOS; Linux container and CI-native Linux/Windows/macOS jobs being added |
| G3 | Every setting works (169-row matrix) on all three OSes | in progress | host 162 verified + 2 new, 0 failing; other OSes not yet run |
| G4 | Outputs independently validated (AVIF, JPEG XL, HEIC, ICC) | open | listed as unverified in tool-settings-verification.md |
| G5 | Silent-ignore settings eliminated | verified (container, host unit tests) | file tools refuse settings they do not read; Linux container matrix 163/0, tool matrix 199/0, settings 51/51. CI-native run pending |
| G6 | `data-convert` `input_delimiter` honoured | verified (CI-native x3) | Rust test; Linux, macOS, Windows CI green on PR 133 |
| G7 | Media: H.264 input, MP4 quality/bitrate/fps/mute/crop/rotate, split/merge, Vorbis, Opus overshoot | open | docs/media-compatibility.md lists each |
| G8 | Packaged Studio launched and exercised on each OS | in progress | desktop-packages.yml has UI jobs; results to be collected per OS |
| G9 | Native Wirl exercised (Swift on macOS, Studio-hosted on Windows/Linux) | open | not run so far |
| G10 | Visual audit of Studio, Wirl, website with baselines | open | 390 browser screenshots exist (simulated); no packaged-app baselines |
| G11 | Website: Chromium, Firefox, WebKit; eight widths; branded 404 | open | Chromium only so far |
| G12 | Website backend failure scenarios | open | |
| G13 | Consent withdrawal clears analytics cookies; privacy page updated | open | |
| G14 | Install, upgrade (0.6.0, 0.7.0), uninstall, recovery | open | v0.7.0 install checked on host only |
| G15 | Security: release-mode fuzzing on all OSes, free-space check on Windows/Linux | open | fuzzing so far: macOS debug build, 11,100 runs, 0 defects |
| G16 | Provenance attestation produced by a real release run | open | workflow step exists, never executed |
| G17 | Performance benchmarks (startup, idle, memory, size) | open | |
| G18 | Licensing and notices complete | open | legal review is external |
| G19 | Docs match implementation | in progress | updated each phase |
| G20 | Signing: unsigned distribution acceptable and disclosed | open decision | see docs/signing.md; a blocker only if the disclosed experience is judged unacceptable |

## Phase log

| Date | Phase | Result |
|---|---|---|
| 2026-12-14 | Colima Docker started | Linux aarch64 container works |
| 2026-12-14 | Linux containers (Ubuntu 24.04, Debian 12, Fedora 42, openSUSE Tumbleweed; aarch64) | Sweep, settings matrix (163 verified, 0 failed, 6 macOS-only rows unverified), settings (51/51) and tool matrix (199 passed) ran. openSUSE with no fonts found a real defect: PDF watermark and page numbers failed for plain ASCII because PDF text used installed fonts only. Fixed by adding the bundled Filewirl Sans to the PDF font pool; openSUSE then passed 72/72 and 163/0 |
| 2026-12-14 | CI tool-verification, first runs | Linux and macOS passed. Windows exposed a POSIX-only limits script (wait4, SIGINT, pgrep); ported it. Windows result for the ported script pending |
| 2026-12-14 | `base64` encode under load (Debian 12 container) | Cancelling a 600 MB encode took 6 to 14 s on some runs because the tool read, encoded and wrote the whole file with no cancel check. Encoding now streams in 3 MiB blocks with a cancel check per block: cancel stops in 0.03 to 0.55 s over three runs and a 300 MB encode peaks at 15.7 MB resident (`/usr/bin/time -v`). Caveat: the limits script's "Peak MB" column reads `ru_maxrss` from `wait4`, which on Linux can include the forked parent's memory, so those figures overstate small tools; use `time -v` for a trustworthy number. Base64 decode still holds the whole file in memory |
| 2026-12-14 | Windows x64 CI, limits script (first run of the port) | Cancel through `FILEWIRL_CANCEL_FILE` works: tools stopped in 0.05 to 2.5 s (`base64` 4.2 s, close to the 5 s limit). Two harness problems, no product defect found yet: the leftover check was case-sensitive and flagged the per-user `Filewirl-worker\processing.lock` that stays by design on Windows; and the 3,000-file `duplicates` case could not start because Windows limits a command line to 32,767 characters (the script now passes as many files as fit, about 24,000 characters). Open question: how Studio and Wirl pass thousands of files on Windows, since a command line cannot carry them. Not yet verified. `archive-create` 7z took 244 s on the runner |
| 2026-12-14 | G5: unused settings refused | `tool_settings` table per file tool; first draft refused `delimiter` for csv-merge/split/clean and the Rust test caught it, fixed. No valid option refused in any matrix run |
