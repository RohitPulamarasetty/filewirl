# Implementation tracker

Working list, newest findings first. Verification levels: **implemented**,
**unit-tested**, **browser-tested** (simulated native calls), **native-verified**
(installed app), **cross-platform verified**, **production-ready**. Nothing below
is production-ready yet.

## Baseline (6 December 2026, `main` at 2de9ae7, after PR #64)

| Check | Result |
| --- | --- |
| `cargo test --workspace` (core + CLI) | All suites pass: 130 core unit tests plus the CLI interface, CLI unit and feature suites (all `cargo test --workspace` suites pass) |
| Studio backend `cargo test` (apps/studio/src-tauri) | 58 unit tests + 1 permissions test pass |
| Studio `svelte-check` / `vite build` | 0 errors, 0 warnings across 192 files |
| CI coverage of Studio | Unit checks only, on ubuntu-24.04 and windows-latest. The full app is built and run on macOS only |

## Measured on one machine (Apple M3, 8 cores, 8 GB, macOS, SSD)

These are single-machine measurements, not guarantees for older hardware.

| Item | Value |
| --- | --- |
| Published DMG (`0.1.0-preview.2`) | 18.2 MB, universal (x86_64 + arm64) |
| Installed bundle | 39 MB: Wirl app, 9.8 MB engine, nested 27 MB Studio |
| CLI release binary | 16.7 MB (arm64 only, `opt-level = "s"`, thin LTO) |
| Installed Studio, idle for 5 h | 27.6 MB resident (native process only, WebKit helper processes not counted), 0.0% CPU over a 20 s sample |
| Minimum macOS in the bundle | 13.0 (`LSMinimumSystemVersion`) |
| Cold start time | Not measured: the installed copy was already running. Needs a clean launch on a quit app |
| Low-end hardware (2 cores, 4 GB) | Not measured. No such machine or VM is set up yet |

## Findings and priorities

1. **Resource governance (high) — wired, partly verified.** The planner in
   `crates/core/src/resources.rs` now drives Studio batches, the CLI
   (`filewirl convert --performance`, `filewirl resources`), the worker gate
   (a slot semaphore, `FILEWIRL_WORKER_SLOTS`, replacing the old system-wide
   single lock), preview size, and a Settings → Performance choice (Automatic,
   Resource saver, Maximum performance). Output files are byte-identical in
   every mode and keep input order. Measured on an 8-core Mac with a release
   CLI: saver 4.9 s, automatic 1.3 s, maximum 0.9 s for the same batch.
   Tests: core, CLI end-to-end for all three modes, Studio backend, and a
   browser contract (`scripts/check-performance-ui.mjs`).
   *Open:* memory detection on Windows and Linux beyond `/proc/meminfo`;
   counting WebView helper processes in the plan; non-image batches (PDF,
   documents) do not use the planner yet; nothing measured on a 2-core/4 GB
   machine. macOS `time -l` peak figures are inflated by the malloc cache; use
   `MallocLargeCache=0` when measuring.
2. **Compatibility floor (high) — measured at build level only.** Release
   binaries already link for macOS 11 (`otool` minos 11.0; Apple Silicon cannot
   run anything older). The only API holding Wirl at macOS 13 was `SMAppService`
   (start at login); it now sits behind `LoginItem.swift` with an availability
   check, and Wirl compiles for macOS 11 on arm64 and x86_64. Nothing has run
   on macOS 11 or 12, and Intel Macs are untested, so the bundle still says
   13.0 and no older version is claimed. Next: boot macOS 11/12 (virtual
   machine or spare Mac), run the app, then lower `LSMinimumSystemVersion` and
   the `-target` flags. Windows and Linux Studio builds do not exist yet.
3. **Measurement exists; old-hardware numbers do not (high).**
   `scripts/measure-performance.py` (`cli`, `app`, `size`, `budgets`) measures
   start time, throughput per mode, peak memory, stray temporary files, and for
   the macOS app the whole footprint including WebView helpers. First run
   (Apple M3, 8 GB): idle total 134 MB (app 40 + WebKit helpers 94; the earlier
   27.6 MB figure left the helpers out), idle CPU 0.3 %, settled start 2.9 s
   uncached and 0.8 s warm, bundle 48 MB. Still needed: the same run on a
   2-core/4 GB machine, and Windows and Linux implementations of `app`.
4. **Video is macOS-only, not absent (high).** The earlier docs and the
   "no video in the engine" note are both true: `crates/core/src/files/media.rs`
   drives `/usr/bin/avconvert` (H.264, HEVC, ProRes, resize, trim) and
   `afconvert`, which exist only on macOS; the portable engine
   (`symphonia`) decodes audio only. Windows and Linux therefore have no video
   tools until a bundled engine is chosen after a licence and size review.
5. **OCR and AI features are out of scope until after v1.0.0.** No models,
   inference runtimes, OCR engines or model-management UI. Conventional
   algorithms (sharpen, denoise, levels, interpolation) stay in scope. The
   catalogue rows for background removal, OCR and transcription were removed.
6. **Audio is decode-only for lossy output (medium).** MP3/Opus/AAC encoding not
   available (see the capability matrix).
7. **Tool-by-tool settings audit not done (high).** Use the spreadsheet workspace
   as the reference and record each tool's decisions here as they are done.
8. **Update flow is unit-tested only (high).** An upgrade between two packaged
   builds has not been run. Production signing keys and Apple credentials are
   still owner actions (see `docs/updates.md`).
9. **Website tool count counts source-available tools.** The Features page lists
   only working tools (85) with no availability filter; the published macOS preview
   includes only the image tools, and the Download page shows each system's
   availability from `downloads.json`.

## Done in this pass

- Reconciled the baseline above with `main` after PR #64 (tests re-run locally). Application UI zoom (Cmd/Ctrl + / - / 0, 75%-200%, persisted, Settings control) is already implemented in `apps/studio/src/interfaceScale.ts`; it has not been checked in the packaged app on Windows or Linux.

- Recovered the competitor research notes (`docs/competitor-research.md`).
- Website corrections merged (PRs #49, #50, #52).
- Website redesign merged (PR #56); core design frozen until release preparation.
  Open: replace the browser-harness screenshots with native 100% captures and
  regenerate the 960px variants once the app UI settles (see `docs/website.md`).
- Added the unit-tested resource planner and wired it into Studio, the CLI,
  the worker gate and Settings (see finding 1).
- Added `scripts/merge-when-green.py`: merges only when every check has
  finished successfully on the PR's current head; a timeout is a failure.
