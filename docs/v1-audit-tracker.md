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
| G8 | Packaged Studio launched and exercised on each OS | in progress (macOS arm64 host done) | macOS: development bundle built with `build-desktop-macos.sh`; `check-studio.py` passes against it (real worker: convert, hash, cancel, close, originals untouched); Home, All tools and Settings screens captured in the running app. Windows and Linux: desktop-packages.yml UI jobs only; no graphical VM available here |
| G9 | Native Wirl exercised (Swift on macOS, Studio-hosted on Windows/Linux) | in progress (macOS host: menu, About, Settings, Open Studio) | Menu-bar app launched from the built bundle; its menu items listed through accessibility; Open Studio started the embedded Studio; About (0.7.0) and Settings windows opened and read. Not exercised: Choose files, Finder Service, drag Wirl, Wirl Setup completion, the file-picker and protected-folder permission prompts |
| G10 | Visual audit of Studio, Wirl, website with baselines | open | 390 browser screenshots exist (simulated); no packaged-app baselines |
| G11 | Website: Chromium, Firefox, WebKit; eight widths; branded 404 | done in PR | evidence and limits in [website-audit-v1.md](website-audit-v1.md); 404 status on the hosting platform still to confirm on a preview |
| G12 | Website backend failure scenarios | done in PR | the site has no serverless functions; its data files and 404 route are covered by `website/scripts/failure-check.mjs` |
| G13 | Consent withdrawal clears analytics cookies; privacy page updated | done in PR | tested with a stand-in for Google's tag; real gtag.js behaviour not exercised (see website-audit-v1.md) |
| G14 | Install, upgrade (0.6.0, 0.7.0), uninstall, recovery | in progress (macOS arm64 host: install and upgrade done) | Published 0.6.0 and 0.7.0 DMGs downloaded, SHA-256 matched `SHA256SUMS.txt`, both universal (x86_64 + arm64), ad-hoc signed, signature verifies, Gatekeeper rejects as documented. `check-studio.py` passes on both. Upgrade 0.6.0 to 0.7.0 by bundle swap under an isolated profile: Light theme kept, welcome dialog not shown again, footer 0.6.0 to 0.7.0, update banner gone. 0.6.0 itself showed "0.7.0 is available" from the live release. The real in-app updater was also run (0.6.0 on a fresh profile: welcome, banner \"0.7.0 is available\", Download update, \"downloaded and verified\", Restart to update): the bundle became 0.7.0, signature valid, Studio relaunched on the same profile, no leftovers. Found: the offer showed the 61.6 MB DMG as 58.8 MB (MiB labelled MB); fixed in a separate PR. Uninstall and recovery (macOS host, scratch folder, throwaway profile): removing the app leaves only WebKit and Caches under the bundle identifier (about 730 KB); a hard kill (SIGKILL) of a 7z job leaves a hidden `.filewirl-*.part` in the output folder, the input is untouched and a rerun succeeds and passes `archive-test`; a corrupted binary fails `codesign --verify` and does not launch, with no dialog; the updater swap and rollback tests pass 10/10. Not done: a new version that installs but will not start (the updater does not roll that back), clean-up of stale `.part` files, Intel Mac, Windows and Linux installers (CI update jobs only) |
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
| 2026-12-14 | Media engine and image-format audit (branch `claude/v1-media-a87924`) | WebM, MKV and AVI to MP4 now work on a default Mac through a temporary Motion JPEG movie (27.5 dB min on a noisy clip); MP4 split and merge work on Apple's converter; crop, rotate, fps, mute, trim and flip apply. Opus `bitrate` held within +3.1% (was +56%) with constrained VBR; Vorbis stereo kept both channels (matches `oggdec` at 77 dB) and the 24-bit Matroska output became 16-bit; the hev1 error now names the sample tag instead of blaming the file; VideoToolbox and libx264 `video_bitrate` overshoot capped (287 and 3,043 kbps; 299 and 3,484 on Debian for 300 and 3,000 requested); with an FFmpeg and hev1 input the route falls back to FFmpeg instead of failing. Host matrix 184 verified, 0 failed, 0 unverified (with the internal extended engine as FFmpeg); Debian 12 full 168 verified, 16 unverified (macOS-only, HEIC and no-FFmpeg rows), FFmpeg rows 3/3 on Debian's libx264. Windows and Linux system routes read from CI run 49323451618 (Windows Media Foundation H.264, 5 codec tests; Ubuntu with FFmpeg 6.1.1, 29 media tests). Not verified: Windows with FFmpeg, HEVC on Media Foundation, any hardware other than this Mac |
| 2026-12-14 | Linux containers (Ubuntu 24.04, Debian 12, Fedora 42, openSUSE Tumbleweed; aarch64) | Sweep, settings matrix (163 verified, 0 failed, 6 macOS-only rows unverified), settings (51/51) and tool matrix (199 passed) ran. openSUSE with no fonts found a real defect: PDF watermark and page numbers failed for plain ASCII because PDF text used installed fonts only. Fixed by adding the bundled Filewirl Sans to the PDF font pool; openSUSE then passed 72/72 and 163/0 |
| 2026-12-14 | CI tool-verification, first runs | Linux and macOS passed. Windows exposed a POSIX-only limits script (wait4, SIGINT, pgrep); ported it. Windows result for the ported script pending |
| 2026-12-14 | `base64` encode under load (Debian 12 container) | Cancelling a 600 MB encode took 6 to 14 s on some runs because the tool read, encoded and wrote the whole file with no cancel check. Encoding now streams in 3 MiB blocks with a cancel check per block: cancel stops in 0.03 to 0.55 s over three runs and a 300 MB encode peaks at 15.7 MB resident (`/usr/bin/time -v`). Caveat: the limits script's "Peak MB" column reads `ru_maxrss` from `wait4`, which on Linux can include the forked parent's memory, so those figures overstate small tools; use `time -v` for a trustworthy number. Base64 decode still holds the whole file in memory |
| 2026-12-14 | Windows x64 CI, limits script (first run of the port) | Cancel through `FILEWIRL_CANCEL_FILE` works: tools stopped in 0.05 to 2.5 s (`base64` 4.2 s, close to the 5 s limit). Two harness problems, no product defect found yet: the leftover check was case-sensitive and flagged the per-user `Filewirl-worker\processing.lock` that stays by design on Windows; and the 3,000-file `duplicates` case could not start because Windows limits a command line to 32,767 characters (the script now passes as many files as fit, about 24,000 characters). Open question: how Studio and Wirl pass thousands of files on Windows, since a command line cannot carry them. Not yet verified. `archive-create` 7z took 244 s on the runner |
| 2026-12-14 | G5: unused settings refused | `tool_settings` table per file tool; first draft refused `delimiter` for csv-merge/split/clean and the Rust test caught it, fixed. No valid option refused in any matrix run |

| 2026-12-15 | G8/G9 on the macOS host | Development bundle (ad-hoc signed, not notarised) built and launched. A first screenshot of Studio was blank because its window sat on another Space; once on the active Space it rendered. **Side effect found and undone:** running the dev bundle left a `Filewirl` login item pointing at the build folder; I removed it. What triggered it is not established (the run included opening Wirl Setup and pressing Escape). Whether a first run can register start-at-login without an explicit tick is worth a follow-up check on a clean account |
| 2026-12-15 | G14 macOS install and upgrade | Done in a scratch folder, not /Applications, with HOME and CFFIXED_USER_HOME pointed at a throwaway folder so the real profile was not touched. Settings live in the webview LocalStorage under the bundle identifier; the app writes nothing else outside its bundle except WebKit and Caches under that identifier (336 KB after a first run). Limits: the swap was done by copy and rename, as the updater does, not by the updater itself; the first screenshots were blank while the Mac was locked or the window was inactive, so GUI checks need an unlocked, active screen |
| 2026-12-15 | G14 real in-app update on macOS | Throwaway HOME, scratch copy of the published 0.6.0 app. Download came from the release (the offer was the universal DMG, 61,643,264 bytes), verified by the app, installed by its own swap, relaunched as 0.7.0 on the same profile. The updater relaunched the menu-bar host too, which I stopped afterwards. Signature check and download verification are the app's own; I did not inspect them further |
| 2026-12-15 | G14 uninstall and recovery on macOS | Findings: (1) `docs/installation.md` said the update check is off until turned on; it is on by default for new installs (documented correctly in updates.md and the privacy page), so the install page is corrected. (2) The uninstall section gave no paths; added. (3) Stale `.filewirl-*.part` files from a killed process are never swept; recorded as a known limit rather than deleting files that a concurrent run might own. (4) Old builds found on this Mac: `~/Documents/filewirl-internal` (1.6 GB, 10 app bundles and internal notes) and `~/Documents/filewirl-research` (8.7 GB, logs and checkouts); not touched |