# 1.0.0-beta.1: progress against the completion brief

Branch `app/product-overhaul`. Nothing is pushed, merged, deployed, tagged or published.
Per-tool results are in [beta-inventory.md](beta-inventory.md).

## Done

| Area | What changed | How it was checked |
| --- | --- | --- |
| Routing | Home picks and drops open the compatible-tool chooser | `check-home.mjs` |
| Tools | Empty CSV input refused; merge page count; repeat runs, locked folders, awkward names and empty input added to the sweep | `sweep-all-tools.py --edges` |
| App design | A colour identity per tool family across sidebar, headers and action bars | `capture-ui-audit.mjs` |
| Native macOS | In a real window of a separate test copy: welcome screen, the chooser opens, "Open With" for an image, audio file and PDF, a PNG converted to WebP on disk, the saved notification, audio playback. Fixed: the opened-file list sat against the sidebar | computer control, 2026-12-22 |
| Support | About card, occasional note, `.github/FUNDING.yml`; both links answer, Sponsors listing is public | `check-support.mjs`, GitHub API |
| Website | A page for each of the 87 tools; full-bleed site icons | `claims-check`, `check-seo`, `seo-validate`, `npm test` |
| Linux | Core, CLI and Studio backend tests: 501 pass on ARM64 Debian in Docker, run as an ordinary user (not a desktop session) | `cargo test` |
| Dependencies | No known advisories or licence problems | `cargo audit`, `cargo deny`, `npm audit` |

## Tool upgrades, 2026-12-21 and 22

| Family | New | Checked with |
| --- | --- | --- |
| PDF | Page editor for signing, filling, marking and redacting; search to redact; blank pages; split by bookmarks or size; repeated watermarks; Bates numbers; crop frame | `check-pdf-editor`, `check-pdf-tools` (Chromium, WebKit), matrix rows |
| Images | Looks, white balance, vibrance, highlights, shadows, sepia, straighten, turned and repeated watermarks, previews that refresh themselves | `check-image-edits`, `check-image-workspace` (Chromium, WebKit), matrix rows |
| Audio and video | Split at points or into equal parts, video target size, frame stepping | `check-media-tools`, matrix rows |
| Sheets, slides, documents | Whole-sheet view with search, selection and totals; slide thumbnails and speaker notes; go to a page | `check-sheet-grid`, `check-page-views` |
| Data and utilities | Highlighting, the line of an error, side-by-side changes (also Word and PDF wording), duplicate groups, more ways to rename | `check-utility-tools`, matrix rows |
| Opening files | Whole folders from Home or by dropping them, with progress, Cancel and a summary; links, hidden files and folders over 1,000 files are left out and said so | Rust tests, `check-home` |
| Notifications | A success no longer replaces an error nobody has read | `check-toasts` (Chromium, Firefox, WebKit) |
| Mac shortcuts | Undo, redo and focus on PDF pages work after a click | `check-image-workspace` in WebKit |
| Website | Tool pages describe the new options, marked as arriving in 1.0.0 while 0.7.0 is the download | all website checks, `npm test` |

Regression on this Mac, 2026-12-22: core and CLI 548 tests, Studio 117, the page checks in Chromium,
the main ones in WebKit, all 87 tool screens at two window sizes in both themes (two findings: one
timing, one real and fixed), `test-tool-limits.py` 93 large-file cases with an optimised engine,
`sweep-all-tools.py --edges`, `test-settings.py` 51 of 51, `test-tool-matrix.py` 266 passed with 19
formats lacking a test file, `test-settings-matrix.py` 215 of 219 with 4 unverified.
The page checks use stand-ins for the native side; the settings are measured on real files.

## Open

- Documents, slides and spreadsheets are viewed, searched and converted; they are not edited in place beyond table cells.
- The new screens and folder opening have not been tried in the real app window, only in the page checks and Rust tests. No installer was built from this work.
- Still unchecked on macOS: Finder drag and drop, picking a file inside the chooser, Wirl "More tools", system notifications, install and uninstall.
- Windows: needs a Windows runner, which means pushing the branch.
- Linux desktop (window, file manager drag and drop, packages, real-file tool sweep, x86-64): needs a runner or desktop VM.
- The Sponsor button appears on GitHub once `FUNDING.yml` is on `main`.
- Live website: not deployed.
