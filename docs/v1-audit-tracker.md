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
| G4 | Outputs independently validated (AVIF, JPEG XL, HEIC, ICC) | verified (host + Debian 12 container) | matrix rows: AVIF (libavif and libdav1d, identical), JPEG XL (pillow-jxl and `djxl`, bit-exact), HEIC (libheif and ImageIO, macOS only), ICC (lcms reference). Details in tool-settings-verification.md. HEIC on Linux not decoded here |
| G5 | Silent-ignore settings eliminated | verified (container, host unit tests) | file tools refuse settings they do not read; Linux container matrix 163/0, tool matrix 199/0, settings 51/51. CI-native run pending |
| G6 | `data-convert` `input_delimiter` honoured | verified (CI-native x3) | Rust test; Linux, macOS, Windows CI green on PR 133 |
| G7 | Media: H.264 input, MP4 quality/bitrate/fps/mute/crop/rotate, split/merge, Vorbis, Opus overshoot | verified with stated limits (host + Debian 12; Windows from CI logs) | docs/media-compatibility.md. Limits: on a default Mac, `quality`/`video_bitrate` for a WebM/MKV/AVI to MP4 and merging H.264 inputs are refused with a reason (Apple's converter has no such setting; no H.264 decoder in the open engine); Vorbis in Matroska is 10 ms long; HEVC through Media Foundation and Windows with FFmpeg not run; Windows ARM and physical machines not run |
| G8 | Packaged Studio launched and exercised on each OS | in progress | desktop-packages.yml has UI jobs; results to be collected per OS |
| G9 | Native Wirl exercised (Swift on macOS, Studio-hosted on Windows/Linux) | open | not run so far |
| G10 | Visual audit of Studio, Wirl, website with baselines | open | 390 browser screenshots exist (simulated); no packaged-app baselines |
| G11 | Website: Chromium, Firefox, WebKit; eight widths; branded 404 | done in PR | evidence and limits in [website-audit-v1.md](website-audit-v1.md); 404 status on the hosting platform still to confirm on a preview |
| G12 | Website backend failure scenarios | done in PR | the site has no serverless functions; its data files and 404 route are covered by `website/scripts/failure-check.mjs` |
| G13 | Consent withdrawal clears analytics cookies; privacy page updated | done in PR | tested with a stand-in for Google's tag; real gtag.js behaviour not exercised (see website-audit-v1.md) |
| G14 | Install, upgrade (0.6.0, 0.7.0), uninstall, recovery | open | v0.7.0 install checked on host only |
| G15 | Security: release-mode fuzzing on all OSes, free-space check on Windows/Linux | in progress (macOS and Ubuntu 24.04 release builds done) | `fuzz-inputs.py` against release builds of main at 3f8dd84: macOS arm64 host seeds 11, 12, 13 (300 rounds, 33,300 runs) and Ubuntu 24.04 aarch64 container seeds 21, 22, 24, 25 (300 rounds, 44,400 runs): 0 defects (no crash, hang, half output or changed original). Not done: Windows release-mode fuzzing, the free-space check on Windows and Linux, other distributions, x86_64 |
| G16 | Provenance attestation produced by a real release run | open (blocked on running the release workflow) | `release-desktop.yml` has the `attest-build-provenance` step (pinned). The v0.7.0 desktop release run (49070878208) recorded no attestation step and the API has none for the 0.7.0 DMG or Windows installer. A real attestation needs a release workflow run, which creates a release; do it with the internal rc build, then check with `gh attestation verify` |
| G17 | Performance benchmarks (startup, idle, memory, size) | in progress (macOS arm64 only) | Apple M3, 8 GB, macOS 27.2, release CLI and a development bundle at 3f8dd84: CLI start 6.2 ms (budget 150); 20 images of 2000 px, 108.7 MB in, same outputs in every mode: resource saver 2.25 s at 39 MB peak, automatic 0.68 s at 121 MB, maximum 0.86 s at 206 MB, no stray files; Studio cold start 1.2 to 3.0 s (budget 4), idle footprint about 150 MB including WebView helpers (budget 300), bundle 37 MB Studio and 68.9 MB with Wirl (budget 150), release CLI 25.8 MB. Idle CPU was 4.6% with an 8 s settle on the first launch of a fresh profile (budget 1%) and 0.2% and 0.0% with a 25 s settle: start-up work, not steady state. Not measured: Windows, Linux, the 4 GB dual-core target machine class, battery |
| G18 | Licensing and notices complete | open | legal review is external |
| G19 | Docs match implementation | in progress | updated each phase |
| G20 | Signing: unsigned distribution acceptable and disclosed | open decision | see docs/signing.md; a blocker only if the disclosed experience is judged unacceptable |

## Phase log

| Date | Phase | Result |
|---|---|---|
| 2026-12-14 | Colima Docker started | Linux aarch64 container works |
| 2026-12-14 | Media engine and image-format audit (branch `claude/v1-media-a87924`) | WebM, MKV and AVI to MP4 now work on a default Mac through a temporary Motion JPEG movie (27.5 dB min on a noisy clip); MP4 split and merge work on Apple's converter; crop, rotate, fps, mute, trim and flip apply. Opus `bitrate` held within +3.1% (was +56%) with constrained VBR; Vorbis stereo kept both channels (matches `oggdec` at 77 dB) and the 24-bit Matroska output became 16-bit; the hev1 error now names the sample tag instead of blaming the file; VideoToolbox and libx264 `video_bitrate` overshoot capped (287 and 3,043 kbps; 299 and 3,484 on Debian for 300 and 3,000 requested); with an FFmpeg and hev1 input the route falls back to FFmpeg instead of failing. Host matrix 184 verified, 0 failed, 0 unverified (with the internal extended engine as FFmpeg); Debian 12 full 168 verified, 16 unverified (macOS-only, HEIC and no-FFmpeg rows), FFmpeg rows 3/3 on Debian's libx264. Windows and Linux system routes read from CI run 49323451618 (Windows Media Foundation H.264, 5 codec tests; Ubuntu with FFmpeg 6.1.1, 29 media tests). Not verified: Windows with FFmpeg, HEVC on Media Foundation, any hardware other than this Mac |
| 2026-12-14 | Linux containers (Ubuntu 24.04, Debian 12, Fedora 42, openSUSE Tumbleweed; aarch64) | Sweep, settings matrix (163 verified, 0 failed, 6 macOS-only rows unverified), settings (51/51) and tool matrix (199 passed) ran. openSUSE with no fonts found a real defect: PDF watermark and page numbers failed for plain ASCII because PDF text used installed fonts only. Fixed by adding the bundled Filewirl Sans to the PDF font pool; openSUSE then passed 72/72 and 163/0 |
| 2026-12-14 | CI tool-verification, first runs | Linux and macOS passed. Windows exposed a POSIX-only limits script (wait4, SIGINT, pgrep); ported it. Windows result for the ported script pending |
| 2026-12-14 | `base64` encode under load (Debian 12 container) | Cancelling a 600 MB encode took 6 to 14 s on some runs because the tool read, encoded and wrote the whole file with no cancel check. Encoding now streams in 3 MiB blocks with a cancel check per block: cancel stops in 0.03 to 0.55 s over three runs and a 300 MB encode peaks at 15.7 MB resident (`/usr/bin/time -v`). Caveat: the limits script's "Peak MB" column reads `ru_maxrss` from `wait4`, which on Linux can include the forked parent's memory, so those figures overstate small tools; use `time -v` for a trustworthy number. Base64 decode still holds the whole file in memory |
| 2026-12-14 | Windows x64 CI, limits script (first run of the port) | Cancel through `FILEWIRL_CANCEL_FILE` works: tools stopped in 0.05 to 2.5 s (`base64` 4.2 s, close to the 5 s limit). Two harness problems, no product defect found yet: the leftover check was case-sensitive and flagged the per-user `Filewirl-worker\processing.lock` that stays by design on Windows; and the 3,000-file `duplicates` case could not start because Windows limits a command line to 32,767 characters (the script now passes as many files as fit, about 24,000 characters). Open question: how Studio and Wirl pass thousands of files on Windows, since a command line cannot carry them. Not yet verified. `archive-create` 7z took 244 s on the runner |
| 2026-12-14 | G5: unused settings refused | `tool_settings` table per file tool; first draft refused `delimiter` for csv-merge/split/clean and the Rust test caught it, fixed. No valid option refused in any matrix run |

| 2026-12-15 | G15, G16, G17 | Fuzzing and performance as above. Method notes: the container's first seed-22 run died on a pip download time-out and was rerun; two seeds gave identical counts by coincidence (checked with seeds 24, 25 and shorter runs, which differ). Performance was measured on a quiet machine after the fuzzing finished, with a throwaway profile |