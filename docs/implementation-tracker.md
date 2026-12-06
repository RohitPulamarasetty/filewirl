# Implementation tracker

Working list, newest findings first. Verification levels: **implemented**,
**unit-tested**, **browser-tested** (simulated native calls), **native-verified**
(installed app), **cross-platform verified**, **production-ready**. Nothing below
is production-ready yet.

## Baseline (7 December 2026, `main` after PR #52)

| Check | Result |
| --- | --- |
| `cargo test --workspace` (core + CLI) | All suites pass: 120 core unit tests, 29 CLI interface tests, 4 CLI unit tests and 21 feature suites |
| Studio backend `cargo test` (apps/studio/src-tauri) | 55 unit tests + 1 permissions test pass |
| Studio `svelte-check` / `vite build` | 0 errors, 0 warnings; build succeeds |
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

1. **No resource governance (high).** Batches run one file at a time
   (`workspace.rs`, the per-file loop near line 2275), so large batches are slow
   on fast machines, and there is no memory estimate or user-facing performance
   preference. Workers get a scrubbed environment but no memory limit.
   *Started:* `crates/core/src/resources.rs` plans workers and preview size from
   cores and free memory for Automatic, Resource saver and Maximum modes
   (unit-tested, not yet wired into Studio, CLI or Settings).
2. **Compatibility floor unknown (high).** macOS 13 is set by choice, not by a
   measured dependency. Next: find the lowest macOS the Tauri shell, Swift Wirl
   app and ImageIO paths allow. Windows and Linux Studio builds do not exist yet.
3. **Cold start and old-hardware numbers missing (high).** Build a repeatable
   measurement script and run it in a 2-core/4 GB virtual machine.
4. **Video is absent (high).** No video decoding or encoding in the engine
   (`symphonia` handles audio only). Needs a licence and size evaluation before
   any dependency is chosen.
5. **No OCR or offline AI (high).** Models must be optional downloads with
   integrity checks and a Settings page.
6. **Audio is decode-only for lossy output (medium).** MP3/Opus/AAC encoding not
   available (see the capability matrix).
7. **Tool-by-tool settings audit not done (high).** Use the spreadsheet workspace
   as the reference and record each tool's decisions here as they are done.
8. **Update flow is unit-tested only (high).** An upgrade between two packaged
   builds has not been run. Production signing keys and Apple credentials are
   still owner actions (see `docs/updates.md`).
9. **Website tool count counts source-available tools.** Of the 85, the published
   macOS download includes only the image tools; the Features page now says so.

## Done in this pass

- Recovered the competitor research notes (`docs/competitor-research.md`).
- Website corrections merged (PRs #49, #50, #52).
- Added the unit-tested resource planner (see finding 1).
