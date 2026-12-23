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

## Round 3 (2026-12-20): consistency pass

### What changed

- One footer architecture: every tool now passes its output summary and primary action through the workspace `wsFooter` slot (`ToolActionBar`). Combine, Split, Images to PDF, GIF frames, Verify and the PDF page tools previously wrapped it in a private `.pdf-action-area`. Measured at 1440x900, 1160x780, 900x700 and 390x740: all 87 tools have exactly one footer; it is 66 px tall on every tool at widths of 1160 and above, is never clipped or off-screen, and the header is visible on all 87 (the PDF editor modes render the same bar inside their body).
- One panel head: PDF, Combine, Split, Images to PDF, Verify and the PDF editor settings use the same 44 px head (13 px title, Reset on the right) as the shared settings panel. Text fields fill the settings column instead of sitting half-width beside their labels.
- Verify (`checksum`) rebuilt onto the stage + panel layout: file list with kind tile, per-file state, Copy; a Compare panel. Compare now matches against any calculated file, not only the first.
- GIF frames rebuilt onto the shared layout: file tray, framed preview with checkerboard, facts chips, a real frame slider bound to the frame number, a Frame panel listing delay, size, position and disposal. Previews are still requested with the existing Preview action (not automatic).
- Narrow windows: the floating Settings button no longer covers pane titles; the PDF board's own Settings button is hidden when the drawer button exists; the Settings page keeps its visible h1 (a hidden h1 broke the heading structure and check-home).
- Compact navigation rail scrolls when the window is short instead of running under its footer buttons; compact items carry a `title` as well as the tooltip.
- Toasts that warn stay until dismissed (existing behaviour); `check-home` now dismisses them as a user would.

### Checks

- `check-home.mjs`: passes (including axe at 1440, 900 and 390). Two steps were updated for the new UI, not loosened: it dismisses the persistent warning toast before clicking the selection summary, and it asserts the editor's file tray lists the 2 files instead of the old "2 images selected" heading.
- `check-tool-registry.mjs`, svelte-check (0 errors), `vite build`: pass.
- `check-image-workspace.mjs`: partly updated (Home, Settings tab, Wirl tab, rail), then fails at the old image editor DOM (`#image-inspector`, `.image-stage`, `.file-list`). It still tests a layout that no longer exists and needs a rewrite. **Not passing.**

### Visual review (light and dark at 1440x900; light at 1160, 900 and 390)

Every one of the 87 tools was screenshotted in the loaded state and reviewed on contact sheets in light and dark at 1440x900. Empty, processing and result states were reviewed by eye only for Convert images, Resize, the PDF organiser and a representative tool per family; the sweep script exercises empty, drop and result paths for all tools but I did not view those screenshots individually. 900 and 390 were checked by geometry for all 87 (no horizontal scroll, header and footer visible, one footer) and by eye for about 10 tools.

### Per-tool checklist

Legend: header, files tray, preview/editor, settings panel, footer all present and consistent. `R` = rebuilt this round, `V` = reviewed by eye in both themes, `G` = checked by geometry at all four sizes.

| Family | Tools | Layout | Reviewed |
| --- | --- | --- | --- |
| images | convert, compress, resize, crop, rotate, adjust, enhance, watermark, canvas, metadata, redact, palette, icons, combine, split, images-pdf, animation | shared workspace (stage + panel + footer) | V G |
| pdf | pdf-organize, pdf-merge, pdf-split, pdf-images, pdf-extract, pdf-rotate, pdf-compress, pdf-properties, pdf-protect, pdf-number, pdf-watermark, pdf-sign, pdf-fill, pdf-redact, pdf-header-footer, pdf-image-watermark, pdf-resize, pdf-unlock | shared workspace (stage + panel + footer) | V G |
| documents | pdf-text, pdf-crop, pdf-target-size, document-convert, document-merge, ebook-convert, office-media, pdf-repair | shared workspace (stage + panel + footer) | V G |
| spreadsheets | sheet-convert, sheet-merge, sheet-edit, csv-merge, csv-split, csv-clean | shared workspace (stage + panel + footer) | V G |
| presentations | slides-convert | shared workspace (stage + panel + footer) | V G |
| data | data-convert, data-format, text-encoding, base64 | shared workspace (stage + panel + footer) | V G |
| archives | archive-create, archive-extract, archive-test, archive-convert | shared workspace (stage + panel + footer) | V G |
| audio | audio-convert, audio-merge, audio-split, audio-tags | shared workspace (stage + panel + footer) | V G |
| video | video-convert, video-split, video-merge, video-gif-edit, video-frames, video-audio, video-mute, video-add-audio, media-strip, subtitle-convert, subtitle-extract, subtitle-add | shared workspace (stage + panel + footer) | V G |
| utilities | checksum, file-hashes, hash-verify, duplicates, file-compare, batch-rename, file-report, file-split, qr-create, qr-read, barcode-create, barcode-read, file-join | shared workspace (stage + panel + footer) | V G |

Exceptions: `checksum` and `animation` were rebuilt this round (R). `archive-test`, `archive-convert`, `media-strip`, `hash-verify`, `qr-read`, `barcode-read`, `file-join` have no preview, so the settings card is centred and sized to its content.

### Known gaps
- Settings text still uses the original per-tool wording in several tools; the plain-language presets (Smaller file / Balanced / Better quality, Keep or Remove audio, All pages / Choose pages) exist in Compress, video, PDF images and a few others but not in every tool.
- Video Quality shows an uppercase "QUALITY" section label above a "Quality" field label.
- The PDF page board keeps its own Settings toggle on wide windows.
- Processing views with per-file progress, cancel and retry are the existing ones; no new failure states were added or fabricated.
- The native (Tauri) desktop build was not run in this pass; only `vite build`.
- Nothing has been merged, released or deployed.

## Round 4: docked workspace (composition change, not a repaint)

Earlier rounds kept the floating-card composition (header, tray card, stage card, settings card, footer card). This round replaced it. Every tool now uses one full-bleed docked layout defined in `apps/studio/src/ui/studio.css` (loaded last):

- Header band (44px tile, 22px title) with a hairline under it.
- Full-width file strip under the header; it expands into the file manager.
- Preview on a quiet canvas surface, with a flush right inspector (no card radius or shadow, 52px head, sentence-case section titles, pill segmented controls, quiet Advanced rows).
- One output dock at the bottom edge: summary block (state glyph, "N files → FORMAT", destination or problem line), optional progress, secondary and primary actions. States: idle, busy (spinner and in-place progress), problem, done (drawn check). Under 760px the summary stacks above full-width buttons. PDF editor boards and Verify and GIF frames use the same dock.
- File manager: grid (thumbnail cards with selection check, order badge, hover actions) and list views; long lists (over 60) stay windowed rows. A layout bug where a windowed list stretched every row to the full list height was fixed (it broke selecting rows in the 300 file check).
- Notifications: kinds `success`, `info`, `warning`, `error`, `processing`, `partial`; one toast per `key` updates in place; optional real progress and actions (Run again). Only the tool dock feeds them, from the real busy, problem and finished state (no timers, no fake progress). Stack sits above the dock and never covers the primary button.
- Result view: check and ring draw only after a real save; each output has a type tile, size and Open or Show.
- Resize handle now sits above the rail so the 7px target is grabbable across its full width.

Checks changed to follow the layout, not weakened: `check-file-settings` (settings is a `complementary` landmark; the result replaces the form so each run is followed by "Change settings and run again"; under 980px the settings open as a drawer), `check-image-workspace` is still stale (see below).

Verified in this round: svelte-check 0 errors; `check-file-manager`, `check-file-settings`, `check-panel-resize`, `check-dropdowns`, `check-search`, `check-home` pass; geometry and screenshots of all 87 tools in light at 1440x900 were reviewed on contact sheets, plus selected tools in dark.

Open: `check-image-workspace.mjs` still targets the pre-workspace image editor DOM and fails; Tauri desktop build not run; narrow-width (390) and dark contact sheets were only spot reviewed after this round; Home, All tools, History and About were not redesigned further in this round.

## Round 5: stages for every tool, honest status, rewritten image check

**Changed**
- Tools with no canvas of their own (archive test/convert, QR and barcode read, and similar) now get an **Overview** stage: what the tool does, the chosen files as cards, and the four steps. It shows only facts the app has (file names, counts, the tool's description). It is not a preview of any result.
- The footer dock is status-first: a problem and the running status are both shown, a cancel is not reported as an error, and the dock is a polite live region.
- Toasts no longer repeat what the dock says (processing and success carry a title only). A partial failure offers "Run again", a failure offers "Try again". Motion is off under reduced motion.
- Short windows (height ≤ 700px) tighten the header band and the file strip so the canvas keeps its room. Controls scrolled into view clear the sticky panel head and the dock.
- Narrow windows: a "files selected" summary on a family page wraps instead of pushing past the edge; segmented options wrap as whole segments.
- Hidden settings keep their re-open handle reachable (it was covered by the preview).
- The Before / After / Compare switch sits above the picture, so drawing and cropping can start anywhere on the image.

**Check rewrite** (`scripts/check-image-workspace.mjs`)
- Ported from the old file list / inspector / sidebar DOM to the docked workspace (file strip + file manager, settings pane, rail). No assertion was dropped. Where the new design changes a contract the assertion states the new contract:
  - the page no longer scrolls vertically at any size (panes scroll inside the dock), so the old "short windows scroll the page" expectation became "never";
  - "Focus preview" was folded into the settings edge toggle; the check hides and restores the settings pane and asserts the typed value survives;
  - PDF page tools keep their settings docked (no hide handle on that layout); the check asserts the pane stays.
- Passes at 1160 and 1050 wide, light and dark.
- `check-panel-resize` had a race (aiming at the handle while the panel was still easing); it now waits for the handle to settle. Eight consecutive passes.

**Verified now**: svelte-check 0 errors; image workspace, home, search, dropdowns, panel resize, file manager, file settings and tool registry checks pass.

**Not verified / still open**
- Full 87-tool screen sweep on this build and the Tauri desktop build are recorded below once they finish.
- Dark and 390px contact sheets for all 87 tools were only spot-reviewed.
- Per-family purpose-built interiors (audio waveform, video timeline, spreadsheet grid, JSON/text editor) are not built; text/data previews still leave empty canvas below the content.
- Home, All tools, History and About were reviewed visually but not redesigned further in this round.

## Round 6: interiors, narrow windows and pages

**Build hygiene**: the 87-tool sweep now runs against a copy of the build (`FILEWIRL_STUDIO_WEB=<copy of dist>`), so interface work and rebuilds no longer wait for it. The standalone Studio bundle is built by `scripts/build-studio-macos.sh` into its own directory.

**Changed**
- Audio has a recording header (tile, name, length) over a centred waveform and transport; the column scrolls instead of overflowing when the pane is short.
- Text, JSON and data previews fill the stage with the note in the footer; a preview that cannot be drawn (documents, slides) shows its own "still processed normally" state instead of an empty page.
- Video that this window cannot play shows the engine's still frame filling the stage with a scrubber card beneath it.
- QR and barcode creators use the docked workspace (content editor with a live character count, options in the settings pane, the save action in the footer) instead of a centred card.
- Rename files: the table of new names is the stage. Name-only tools (rename, duplicates, file information, checksum lists, split/join, verify) no longer draw a content preview of the first file.
- Narrow windows: the Settings button has its own strip above the stage and no longer covers the preview header or page controls.
- Settings page keeps one frame (the section list no longer shifts between sections); settings fields no longer stack legacy padding.
- GIF frame panel: grid rows keep their natural height, so the Frame number stepper no longer overlaps the details.
- Single-choice "source" selectors in image metadata and palette are hidden until a saved copy exists. About: update card and sidebar highlight fixed (earlier in this round). History: output line spacing.

- Archive creation uses the Overview stage; the Overview no longer shows a file name that is not the subject.
- The Before / Edit preview / Compare switch floats over the picture frame, so a preview appearing no longer moves the picture (`check-layout-stable` caught the 56px jump).
- Light theme: footer detail text meets contrast (the dimming opacity was removed).

**Tests ported, not weakened** (each asserts the same behaviour against the docked DOM): `check-new-tools` (settings pane, "Change settings and run again" after a result, "Clear all files", typed codes in the docked workspace; the PDF sections run at 1280 wide, light and dark; the 390px drawer variant is covered by `check-tool-screens`; four recorded folder ids in `ui-calls.json` became `null` because Reset now clears the folder), `check-tool-screens` (typed-code link), `check-updates-ui`, `check-performance-ui` (Settings sections; the cleanup result is a notification), `check-toasts`, `check-tablet` (drawer button and pane). All pass.

**Still stale (legacy DOM, not ported)**: `check-split-image` and `check-combine-images` target the old combine/split file list (`.combine-list`, `.combine-item`, `.combine-settings .run`) that the shared file manager replaced. Reordering is covered by `check-file-manager`; the combine/split geometry, zoom, preset and saved-state assertions in those two scripts are NOT currently exercised.

**Verified**
- Full 87-tool screen sweep (layout, overflow, axe, drop targets, loading/error/success states) at 1160, 760, 360 and 1440 wide in light and dark: clean, run on a copy of the build so development continued. Two small commits after that copy (archive creation overview, overview caption) were re-run on their nine tools: clean.
- svelte-check 0 errors. `check-image-workspace` (1160 and 1050, light and dark), `check-layout-stable` (Chromium, Firefox, WebKit), `check-tablet` (three engines), `check-toasts` (three engines), home, search, dropdowns, file manager, file settings, panel resize, tool registry, new-tools, updates, performance, handed-files.
- Rust `ui_contract` tests pass against the updated fixture.
- The standalone Studio release bundle builds from the final source (`scripts/build-studio-macos.sh`: release build, registry sync, notices check, svelte-check) and its process stays running for 8 seconds when launched. Ad-hoc signed development bundle only.
- Screenshots reviewed: all 87 tools at 390px dark (before the last narrow-window fixes), plus the families named above in light and dark.

**Not verified / open**
- Rendering inside the Tauri window was not inspected; only process start was confirmed. Native file choosers, drag-and-drop and real audio/video playback in the system web view were not exercised (the browser doubles cannot play these formats, so the fallback states are what was reviewed).
- No video timeline with frame thumbnails and no spreadsheet cell editor beyond the table preview.
- Light 390px contact sheets for all 87 tools and dark 1280 sheets were spot-reviewed, not exhaustively.
- Per-tool checklist: all 87 open to a stage, settings pane and footer with the lifecycle states exercised by the sweep. Purpose-built interiors: audio, video (when playable), PDF pages and editor, images, archives, tables, text/data, documents and slides, QR/barcode typed start, rename table. Every other tool uses the Overview stage.

## Round 7 (2026-12-21): editors, timeline and native inspection

**Added**
- Table editor: single cells are typed straight into the preview and saved into a new file. The engine gained `TableEdit.cells` (rows and columns counted from 1, bounds checked, one file only, Rust test). Rows below the preview are saved unchanged; editing a cell selects the shown sheet.
- Video timeline: real frames, draggable trim handles, scrubbing and hover time. Frames come from the window's own decoder when it can play the video (the bundled media engine has no H.264 decoder); otherwise from the engine; with neither, a plain track.
- Text viewer: find with match navigation, line wrap, and a formatted JSON view that changes the view only, never the file.
- Settings "At a glance", History visible in the rail at laptop heights, one highlighted rail page, handed-file chips on category pages, two-line tool descriptions, soft arrival motion.

**Checks**: `check-split-image`, `check-combine-images` and `check-wirl` were ported to the current layout without dropping assertions, so the earlier "still stale" note no longer applies.

**Native inspection (release build, macOS, ad-hoc signed, background control)**
- Exercised: native file dialog with format filtering; Open With handing a file to the app; real audio playback with a moving playhead; saving WAV to M4A (8 s output); editing a CSV cell and saving (new file has the value); originals unchanged in both; real H.264 playback, timeline frames, trim-handle drag; window resize to the drawer layout; dark and light rendering.
- Found and fixed natively: black timeline tiles, the timeline overlapping the picture (WebKit grid sizing), a narrow-window width and gap fault, a bulleted file list on category pages.
- The media engine used for the video pass was copied from the installed Filewirl app into the test bundle; this local build does not build its own.

**Screenshot review after the sweep**: every tool's loaded screen was reviewed at 1160 wide (light and dark between them), success screens at 1160 light and loaded screens at 360 dark. It found what the automated rules missed, now fixed: a collided export choice in Images to PDF, a word broken mid-way in Compress PDF, and at phone width overlapping GIF footer buttons, cut-off file counts and a tiny page preview. The full 87-tool sweep passed again on the fixed build (1160, 760, 360 and 1440 wide). `check-split-image` and `check-image-workspace` each failed once in a batch run and passed when rerun alone.

**Drag-and-drop from Finder** (same kind of build, screen control): a CSV dropped on Home opened Spreadsheets with it selected; a PNG dropped there was added and the converter named it as unreadable with a Remove action; a second CSV dropped into the open tool was added to the files. Only CSV and PNG were dragged, and no folder.

**Not verified**
- Not every tool, state, size and theme combination was looked at by eye.
- Windows and Linux windows.
- Free-text editing of documents or JSON is not offered: no tool saves typed text.
