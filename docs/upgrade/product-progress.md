# Product redesign progress

## 2026-12-20 course correction (branch `app/product-overhaul`)

The earlier passes mostly adjusted existing layouts. This pass rebuilt presentation pieces that every tool shares. Evidence is from the running built app (Playwright/Chromium with native doubles), not from the packaged desktop app.

Rebuilt and verified by screenshot:
- **Empty state, all tools** (`DropStart.svelte`): the empty workspace is now the loaded layout with nothing in it: file bar (0 files), a drop area that fills the workspace with format chips and drag-over ring, a skeleton settings column ("appears once you add files") and a disabled footer. The visible tool header (icon, title, description) now shows until files load on every tool, instead of only some. Used by image, PDF, file-tool, combine, split, animation, checksum and images-to-PDF workspaces.
- **Media player** (`MediaPreview.svelte`): native controls replaced by a custom transport (play/pause, clock, seek bar that shows the trim range, mute and volume, full screen for video, ±10 s for audio), a waveform card with a live playhead, click-to-seek and the trim band. Playback stays inside the trim range. Checked against a real recorded WebM served to the sweep (`FILEWIRL_PLAYABLE=1`), not only stills.
- **Text/data preview** (`TextPreview.svelte`): editor view with line numbers, JSON highlighting in both themes, size/line count, copy, and a real validity verdict (`JSON.parse` on the whole file; a partial preview says "Partial preview" rather than claiming validity). It also renders saved results.
- **File chips** select the previewed file (media, text, table previews); the redundant "File" dropdowns were removed; the active chip is highlighted (the first chip was hard-coded as active before).
- **Archive contents** read as a table: column header, folder/file icons, hover and chosen rows.
- **Image file panel** header uses icon actions; the compact strip is a keyboard stop.
- **About** is a compact product card (logo, version pill, privacy points, link buttons); content unchanged.
- Fixed a regression from the earlier uncommitted work: the visually hidden tool heading overflowed at 390 px and made PDF tools scroll sideways.

Not done, stated plainly: Merge PDFs still shows file covers, not the grouped page grid in the reference; no output-before-save preview was added for tools without an engine preview (data tools show the source, validated, and the saved result afterwards); the Home, All tools, History and Settings pages were reviewed and left as they were because they already match the references closely; sidebar and tray animations were not re-timed; no desktop (Tauri) build, Windows or Linux run; Firefox and WebKit not run. The per-tool tracker gates in `product-tool-tracker.json` stay open.

## 2026-12-20 session (branch `app/product-overhaul`)

- Repository reconciled: branch cut from `origin/main` (website PRs #144/#145 merged there); the earlier uncommitted application work was committed in three logical commits; website, README and website docs were left uncommitted and untouched. A full pre-change snapshot exists as `refs/backup/pre-overhaul-2026-12-20`.
- Baseline on this host (macOS, Chromium via Playwright): Studio type check 0 errors; production build ok; core library tests 278 pass; `pdf_preserve` 3 pass; Tauri crate 111 pass (2 ignored); every-tool open check 87/87; image workspace, panel resize, search, dropdown, PDF page/model and handed-file checks pass. Localhost binding works here, unlike the 2026-12-19 session.
- Defects found by the full 87-tool screen sweep and fixed: action-bar secondary buttons clipped at 360 px (a global `white-space: nowrap` outranked the scoped rule); palette drop failures invisible with no files loaded; the palette test double ignored fail/hang modes. Stale `check-file-settings` updated for the action bar.
- UX fixes: image workspace shows one file area at a time (compact strip, or the list with its own Collapse control); PDF list modes now dock the action bar at the window bottom. Re-verified with the screen sweep over all 17 image and all 22 PDF-family tools and the image workspace suite at 1160/760/360 px in both themes.
- Not done and not claimed: the full 87-tool sweep has not been re-run after these layout changes (image and PDF subsets only); Firefox and WebKit were not run this session; no desktop build was run; no per-tool output validation was repeated; the 87 tracker gates remain open. Known visible issues: the preview shifts ~15 px when the status line appears; the video workspace caption sits behind the action bar at 1160x780; tablet (760 px) layout stacks a tall file list above a small preview.

## 2026-12-19 verification note

- The worktree starts with extensive uncommitted Studio, core and website changes. No existing work was reset or staged. The registry still has 87 tools and all individual verification gates remain open.
- The Studio type check and production web build passed. Core library tests passed (278). The full workspace suite reaches a HEIF output validation failure in `every_existing_static_format_routes_into_lossless_or_explicit_jpeg_pdfs` on this sandboxed macOS host; `sysctlbyname` for `kern.hv_vmm_present` is denied. Do not report full CI green.
- Six AAC/M4A tests initially failed because the installed `afconvert` binary rejects `aac` and `alac`. System encoder capability now probes a real short WAV encode, excludes unavailable outputs and avoids the broken Apple route. The codec report and capability-specific tests use that result. The system AAC tests continue to exercise encoding on hosts that have it; a separate assertion checks advertised formats against real encoder availability.
- Local browser scripts cannot bind to `127.0.0.1` in this environment (`EPERM`). The installed native Studio inspected through its window is version 0.7.0, not this 1.0.0 worktree. No current UI screenshot, responsive/browser pass, Windows/Linux run or per-tool output sign-off was obtained here.
- Git staging is blocked by `.git/index.lock: Operation not permitted` in the current read-only Git metadata mount. No commit or PR was created in this session.

Updated 2026-12-17. This is a resume log, not a release sign-off. The 87 individual tool gates in `product-tool-tracker.json` remain open until each tool's settings, rendered states and actual output have been checked.

## Implemented so far

- `product-redesign-plan.md` defines the adaptive workspace architecture and phases. `product-tool-tracker.json` contains one registry-derived entry per tool with a workspace type, settings rows from the backend test matrix, owner and explicit verification fields. `scripts/check-product-coverage.py` checks registry drift and reports every incomplete tool; `--strict` is intended as a final gate.
- The non-image/PDF workspace has a compact input dock that expands for file management, a wider preview stage, narrower inspector, backend-aware format choices for several pure conversions and a shared bottom `ToolActionBar`. The DOCX preview validates Office package structure before rendering; a real minimal DOCX is used for the visual fixture.
- The image workspace has compact file context above the stage, a collapsible file area, conversion choices that exclude a single source format for pure conversion, and the shared action bar. The PDF workspace has compact file context, an expandable file tray and bottom actions. Specialist combine, split, images-to-PDF, animation and checksum workspaces have their processing controls moved to the same bar.
- Prior functional changes remain in the worktree: Wirl handoff routing by actual file types, PDF page-label preservation through edits, settings error handling, preview zoom/pan, and website privacy/claims improvements.
- Website has explicit published-release capability metadata, improved shared content/404 treatment and a corrected accessibility audit. Final v1 app screenshots are intentionally pending the completed app.

## Evidence gathered

- Studio Svelte type check: 0 errors and warnings. Production web build completed.
- All 87 tools opened at three browser widths in the shared shell check before the last specialist-action migration. This is an opening check, not individual tool verification.
- A native macOS development bundle was built and signed locally. `scripts/check-studio.py` passed after updating removed Pillow API calls; it independently read output pixels, dimensions and hashes and checked source preservation across its image, animation and checksum cases.
- A current 1.0.0 engine paired with the installed 0.7.0 open-format `filewirl-media` executable passed the offline sweep: 87/87 tools, 76/76 damaged-input cases, originals unchanged. The media executable is a verification dependency here, not yet a newly packaged 1.0.0 artifact.
- The backend settings matrix checked 204 rows: 200 verified and no failures. Four need optional local codecs or readers: three H.264/HEVC MP4 cases require an FFmpeg build with an H.264 encoder, and JXL readback requires libjxl. These remain open in the individual tool tracker.
- PDF page preservation tests generated and read actual PDFs. Visual sweeps reported zero measured overflow findings for PDF and representative file workspaces; inspected screenshots show the document stage now uses the available area and a genuine DOCX preview renders.
- The latest image/PDF interaction suite passed Chromium at 1160, 760 and 360 pixels in both themes after the specialist-action migration. A broader 87-tool state sweep on the preceding build exposed dark-mode error contrast, keyboard access to two scroll regions, palette/animation error visibility and animation overflow at 360 pixels. The shared danger token, scroll targets and palette error placement have been corrected in the current build; a focused rerun is pending. The earlier sweep is diagnostic evidence, not a clean full pass.
- Website test suite, SEO validation and 390px Chromium audit passed with the published 0.7.0 claim gate. No website deployment or release publication occurred.

## Remaining work, in phase order

1. Complete the focused visual rerun, then repeat the 87-tool state sweep on the current build. Inspect all specialist workspaces at small and large sizes and resolve any remaining error visibility or action placement issues.
2. Implement a reusable capability descriptor and migrate all tool setting dependencies from scattered ID branches. Inventory frontend fields against backend options for every tool. Verify no-op and mixed-format conversions across all categories.
3. Individually audit all 87 tools with genuine fixtures: empty, loaded, advanced, preview, processing, success and error states; light/dark, small/large and keyboard; read back outputs. Record evidence and bugs per tracker entry. This has not been completed by shared-component checks.
4. Complete native Wirl/Studio window navigation and repeated handoff verification. The desktop UI automation currently targets Windows/Linux; a macOS window inspection workflow is still needed.
5. Build and test the optional media engine for full open-format audio/video coverage. Windows and Linux native runs remain pending. Measure startup, CPU, RAM and package size against a same-machine pre-redesign baseline.
6. Finish website page-by-page visual review, replace old product screenshots with final app captures, verify truthful v1 claims and rerun full accessibility/SEO/privacy suites.
7. Run all security, dependency and packaging checks, review staged files, push a focused PR and resolve CI. Prepare v1.0.0 artifacts without publishing a release.

## Known verification limits

The browser doubles validate layout and interaction contracts, not native file output. The macOS native smoke suite covers specific workflows, not all 87 tools. No Windows or Linux run, final v1 package, complete before/after performance result, or public release is claimed. A raw ZIP error seen in an older screenshot came from an invalid test DOCX; real malformed Office files are now validated and shown a controlled message, and a real DOCX fixture renders in the browser audit.

## 2026-12-20 shared workspace layer and motion

Built and committed:

- `workspace.css`: one tool header, panel heads (`PanelHead.svelte`), a single settings grammar (stacked label, full-width control, hairline groups), the floating Output footer and a Merge view that shows the merged document as pages grouped by source file. Image, PDF and file tools use the same composition.
- `motion.css`: 120-240 ms ease-out motion for file chips and rows (Svelte transitions), tray opening, accordions, buttons, toggles, segmented controls, cards, dialogs and toasts. All of it is switched off under `prefers-reduced-motion`.
- History: a framed toolbar and an explanatory empty state with a "Turn on history" action.

Constraints found while verifying:

- The image stage measures its pointer maths from layout, so it is not animated, and its tool header is hidden at 1100 px and narrower (the name stays in the breadcrumb). An accordion height transition and an animated page entrance both broke the redaction drag at 1050 px; both were removed.

Checks run: svelte-check 0 errors; every-tool 87/87 at three widths; image workspace suite at 1160 and 1050 px, light and dark; tool-screens subsets (video, data, archive, PDF merge/split, images, combine, split) clean at 1160x780 and 360x480.

Not done: the expanded file manager is still per-workspace (no shared multi-select/bulk component), no spreadsheet grid preview, no output preview before saving for tools without an engine preview, Home/All tools/Settings were restyled only through shared tokens, Firefox/WebKit and the Tauri desktop build were not run, and the full 87-tool sweep was not repeated after this change.
