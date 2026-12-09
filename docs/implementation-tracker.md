# Implementation tracker

Working list, newest findings first. Verification levels: **implemented**,
**unit-tested**, **browser-tested** (simulated native calls), **native-verified**
(installed app), **cross-platform verified**, **production-ready**. Nothing below
is production-ready yet.

## Checkpoint 8 December 2026 (version 0.2.0)

Current state is in [release readiness](release-readiness.md) and the
[tool matrix](verification-matrix.md). Next: hand testing of the internal
builds, native screenshots, document and watermark previews, then fixes from
that testing.

## Since the 6 December baseline (to 8 December 2026)

| Area | State | Verification |
| --- | --- | --- |
| Media engine (LGPL, open and extended builds) | Merged | Unit-tested; open build checked in CI; universal macOS bundle built locally |
| Media workspaces: preview, trim, frames, waveform, presets | Merged | Unit-tested and browser-tested; **not** tried in an installed app |
| Updates on Windows and Linux | Merged | Real packaged upgrades on CI with throwaway keys; nothing published |
| Installed-app processing | Merged | Command-line and worker runs on installed Windows, deb and rpm builds; Studio's window, file choosers and drag and drop not exercised |
| Native macOS UI | Barely checked | Launch, welcome dialog and Home in dark appearance only |

Open: native UI pass on all three platforms; notifications and their preferences;
onboarding and file-manager integrations; Windows and Linux packages in the
release workflow; production signing ([signing](signing.md)).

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
4. **Release video support is limited to open formats (high).** The
   open-formats engine cannot read H.264, HEVC or AAC. Distributing those is an
   owner and legal decision.
5. **OCR and AI features are out of scope until after v1.0.0.** No models,
   inference runtimes, OCR engines or model-management UI. Conventional
   algorithms (sharpen, denoise, levels, interpolation) stay in scope. The
   catalogue rows for background removal, OCR and transcription were removed.
6. **Lossy audio output needs the media engine (low).** MP3 and Opus come from
   it; builds without it say so.
7. **Tool-by-tool settings audit not done (high).** Use the spreadsheet workspace
   as the reference and record each tool's decisions here as they are done.
8. **Updater not yet tried against a real earlier release (high).** The 0.3.0
   feed is signed with the production key and verified, and tampered or
   wrong-version packages are rejected in CI with throwaway keys, but no
   installed copy has updated from one published release to the next (planned
   for 0.3.1). Apple notarization and Windows signing certificates are not
   held. A new version that fails to start is not rolled back.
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
