# Studio UI reconstruction: status

Branch `app/product-overhaul`. Pre-change snapshot: `refs/backup/pre-ui-reconstruction-2026-12-20`.
This file records what is built and what is not. Nothing here is marked done because a route renders:
each row names what was changed and how it was looked at.

## Decisions

| Area | Choice | Why |
| --- | --- | --- |
| Sans typeface | Geist Variable (`@fontsource-variable/geist`, OFL-1.1) | Tuned for UI sizes, tabular numerals, no stock "AI" look; Anthropic's frontend-design guidance advises against defaulting to Inter. Self-hosted, bundled by Vite, so first launch needs no network. Licence text is retained in `assets/licenses/STUDIO-WEB-NOTICES.txt` and `THIRD_PARTY_NOTICES.md`. |
| Mono typeface | Geist Mono Variable (OFL-1.1) | JSON, hashes, version, technical metadata. |
| Palette | Indigo `#4654D8` (light), periwinkle `#A0ABFF` fill (dark); navy ink; cool off-white canvas; category accents are cues only | Refined starting values from the brief; text contrast checked by axe. |
| Motion | Native CSS transitions, keyframes, Svelte `flip`/`scale`/`fly`; tray expands with `grid-template-rows` | No animation library is justified. Three.js is not used. |
| Skills | Anthropic `frontend-design` and `sveltejs/ai-tools` guidance, read only | No third-party install scripts were run. |

## Architecture

- `src/ui/tokens.css` is the single token source (type, space, radii, elevation, motion, category
  accents, both themes). Legacy `--fw-*` names stay as aliases so unmigrated screens follow it.
- `src/ui/base.css` typography, scrollbars, focus ring, canvas. `src/ui/shell.css` +
  `src/shell/Sidebar.svelte` navigation rail. `src/pages/Home.svelte` + `ui/home.css`,
  `ui/catalog.css` (All tools), `ui/about.css` (About pane).
- **The shared tool workspace** (`src/workspace/`, styled by `ui/workspace.css`):
  `ToolWorkspace` (header, notices, tray, stage, settings, footer; settings collapse on desktop and
  become a drawer under 980 px; a `wsBody` slot for page-based tools), `ToolHeader`, `FileTray`
  (collapsed strip that expands into the existing windowed `FileManager`), `PreviewStage`,
  `SettingsPanel`, `ResultView`. Existing action bar (`ToolActionBar`) is the persistent footer.
- Loaded last in `main.ts`, so these layers win over the legacy `style.css`/`design.css`/`premium.css`.

## Migration checklist (per family)

"Migrated" means the screen now renders through `ToolWorkspace`/`FileTray` and was captured and viewed
with real files in the running app. "Interior legacy" means the preview or controls inside the new
frame are still the earlier components.

| Family / screen | Tools | State |
| --- | --- | --- |
| Tokens, fonts, light and dark themes | all | Built |
| Navigation rail, tooltips, compact state, drawer under 850 px | all | Built |
| Home dashboard | - | Built |
| All tools (grid/list, compact cards) | - | Built |
| About pane | - | Built |
| Files tools: documents, presentations, spreadsheets, data/text, archives, audio, video, utilities, QR/barcode | `FilesWorkspace` | Migrated frame. Interior legacy: media timeline/trim, sheet viewer, archive tree use the earlier components restyled; text/data view fills the stage as an editor |
| PDF tools (organise, merge, split, extract, rotate, compress, protect, sign, fill, ...) | `PdfToolsWorkspace`, `PdfEditor` | Migrated frame, page board and editors in the custom body. Interior legacy: page cards and editor toolbars |
| Image tools (convert, compress, crop, resize, edit, palette, ...) | `App.svelte` image branch | Migrated frame with real thumbnails in the tray, existing preview/crop/compare stage |
| Images to PDF, Combine, Split | own workspaces | Migrated (tray with reorder/remove, preview, settings, footer) |
| GIF frames, Verify a file | own workspaces | Migrated frame; interior legacy |
| Settings | - | Restyled only (earlier layout: section nav + cards); not rebuilt |
| History | `HistoryWorkspace` | Restyled only; not rebuilt |
| Top bar / breadcrumb | - | Restyled; still inline in `App.svelte` |
| Empty/drop-start screens | all | Earlier `DropStart`; not redesigned |
| Processing view with per-file progress, partial-failure and retry states | all | Not built; tools keep their existing busy/progress/error handling in the footer |
| Virtualised file list for hundreds of files | tray manager | Built earlier (`FileManager` windows 300 files; `check-file-manager.mjs`) |
| Tool definition schema for future tools | registry | Not done (registry JSON unchanged) |

## Verification

- `svelte-check`: 0 errors. `vite build`: succeeds.
- `check-file-manager.mjs`: passes (windowing, selection, reorder, axe in both themes).
- `check-tool-screens.mjs` (every tool, light/dark, normal/tablet/minimum 360x480/wide, axe, overflow,
  focus): subset of 12 tools (one per family) was driven to a clean result after fixing drawer controls
  left focusable when closed, chip-strip clipping, tile contrast, unfocusable scroll panes and narrow
  overflow. A full 87-tool run was started last; its result is recorded in the commit message or PR
  notes, not assumed here.
- Screens were captured and viewed at 1440x900 in light and dark for: video, audio, archive, data,
  PDF merge/organise/sign, image convert/crop, Images to PDF, Combine, Split, GIF frames, Verify.

## Known limits

- `scripts/check-image-workspace.mjs` (2.8k lines) asserts the old layout (starts with `.home-tool`
  on the old Home and uses `.file-list`, `.inspector`). It fails and must be rewritten for the new
  workspace; it was not changed here.
- `scripts/check-home.mjs` fails at the final "Resize summary" step. Not yet shown to be unrelated to
  this work; compare against the backup ref before release.
- Dead scoped CSS remains in `FilesWorkspace.svelte`, `PdfToolsWorkspace.svelte` and `design.css`
  (svelte-check reports ~49 unused-selector warnings). It is harmless and should be pruned.
- `App.svelte` is still the large controller for the image tools; only its template was moved onto
  the shared workspace.
- Nothing has been merged, released or deployed.

## Round 2 (2026-12-20): pages rebuilt

| Page | State | Notes |
| --- | --- | --- |
| Home | Rebuilt | Gradient hero restored (status chip, title, intelligent search, example chips). Below it: Continue, drop zone, Favourites (only when set), Popular tools (favourites excluded), file types, privacy strip. No tool is listed twice. |
| Settings | Rebuilt | Tabbed page with icon navigation and one topic at a time; visual theme cards. Setting logic is unchanged. |
| History | Rebuilt layout | Summary strip (tasks, files, tools, space saved), aligned toolbar and lists, fixed detail facts list. |
| About | Rebuilt | Branded hero with real logo, version, update status; privacy points; links list; licensing and credit; licence viewer. |
| Top bar | Restyled only | Not extracted into a component. |

Checks run after this round: svelte-check (0 errors), vite build, check-search, check-dropdowns, check-panel-resize, check-file-manager, and check-tool-screens on 14 representative tools at 1160x780 and 360x480.
The hero's `overflow:hidden` clipped the search results list (caught by check-home); the clip now applies to the aurora layer only.

### Still open
- `check-home.mjs` now passes Home-specific steps but fails at the old image "selection summary" heading, which the shared workspace replaced. It and `check-image-workspace.mjs` assert the old layout and need rewriting.
- Full 87-tool sweep was not re-run after this round.
- Not yet redesigned: media timeline/waveform, sheet grid, archive explorer interiors; drop-start screens; plain-language presets in every tool; processing/partial-failure views; tool-definition schema.
