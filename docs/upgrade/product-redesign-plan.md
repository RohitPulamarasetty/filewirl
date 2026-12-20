# Filewirl 1.0 product experience plan

Status: in progress. Source of truth for individual tools: `product-tool-tracker.json` (87 entries generated from `apps/studio/src/toolRegistry.json`). This extends `PLAN.md` and its functional, security, platform, website and release audits. It does not supersede their findings. PR #142 was merged into `main` as `f82475a`; this work is on `codex/v1-product-quality`. No public release is authorised.

## Product inventory and diagnosis

Studio has 87 tools: 17 images, 18 PDF, 8 documents, 6 spreadsheets, 1 presentation, 4 data/text, 4 archives, 4 audio, 12 video and 13 utilities. Navigation and the image editor live in `App.svelte`. PDF tools live in `PdfToolsWorkspace.svelte`; most other tools live in `FilesWorkspace.svelte`. Combine, split, images-to-PDF, animation and checksum also have separate workspaces. The current shells duplicate file management, settings, preview selection, progress and save controls. The main non-image/PDF workspace has many tool-ID branches and resets settings on tool changes. Registry format contracts and Rust media capabilities exist, but the UI does not use a complete operation-capability model.

The current journey branches too early: enter a category or tool, pick files, manage files in a permanently allocated column, configure a tall inspector, then find a processing button in that inspector. Wirl handoff enters categories with files but must not pick an arbitrary tool. The desired journey is: bring files or choose a task; see compatible tasks and a compact file summary; expand file management when needed; work in a stage appropriate to the task; configure relevant options; use one bottom action area; inspect outputs and history. The active preview item and the selected processing set are distinct states.

Existing specialist previews are valuable: image canvas, PDF page board, table, document, text, archive tree and media playback/timeline. Keep their processing and preview contracts while moving their chrome into shared components. The attached sketches are workflow references; the permanently visible left file column in the conceptual wireframe is not a universal requirement. The current screenshots show wasted empty space, inconsistent run locations, cramped settings and a raw document ZIP error. These are acceptance defects, not visual preferences.

## Architecture decision

Use a **task-adaptive workspace shell** with four composable regions: a compact input summary and expandable file tray, a full-size stage, an optional inspector, and a bottom `ToolActionBar`. The file tray opens inline for short batches and as an overlay/drawer when the stage would become too narrow. Large batches get list/grid management and selection tools. The inspector is contextual and can collapse or move below the stage at narrow widths. The action bar belongs to the workspace shell, never inside the settings scroll area. On a small window it wraps into two rows without covering content. A focus mode collapses chrome while preserving a visible way back and the action bar.

Alternatives considered: a permanent three-column shell wastes stage area for one or two files; a single long page loses action visibility and makes preview navigation slow; a drawer-only file model hides batch context and adds steps. The adaptive shell combines immediate context with expandable management. Use one shared design language and control system, with stage adapters chosen by actual task and file capability, not an identical preview forced into all tools.

Workspace stage types: visual canvas (image, crop, stamp, redaction, sign); page/item board (PDF pages, combine, split, presentation/media collections); conversion/inspection (document, spreadsheet, archive, image and simple format conversions); structured data (tables, text, comparisons, renaming and manifests); media timeline (audio, video, subtitles, GIF); simple operation (hash, metadata, QR/barcode and checks). The tracker assigns one type to every tool. A tool may offer a secondary preview mode where useful. Stage adapters must represent real decoded data and give accurate, safe errors when preview is unsupported.

## Shared contracts and components

1. `WorkspaceShell`: owns responsive regions, focus mode, status announcements and scroll boundaries. Category landing screens show loaded files and compatible tools without implicit selection.
2. `FileCollection`: one reusable model and view for compact cards, expanded list/grid, drag and drop, reorder, multiselect, replace, remove, clear and keyboard access. Store active preview ID separately from processing selection IDs. Preserve files across compatible tool switching; never pretend an unsupported file is usable.
3. `ToolActionBar`: primary action, optional preview action, count/output summary, progress, cancellation, success/error and duplicate-submit guard. It is anchored to the workspace bottom and tested with long settings and small windows.
4. `SettingsPanel` and controls: one typography/spacing scale, labels, descriptions, selectors, segments, numbers/units, sliders, toggles, colour, reset and disclosure. Group essential, contextual, export and advanced options. Every visible option must map to a backend parameter or relevant UI action.
5. Capability descriptor: combine registry input/output contracts, `file_tool_formats`, and runtime codec/system availability. Derive output choices from selected sources. Exclude meaningless same-format default for pure conversion, retain explicit re-encode where useful. Revalidate dependent settings on input/format changes. Reject unsupported combinations before processing, with backend validation remaining authoritative.
6. `PreviewStage` adapters: preserve existing specialist components, standardise fit/actual/zoom/reset/fullscreen and navigation where applicable, and expose useful representations for office, table, text, archive, audio/video and comparison tasks. Fix preview failures at the read/parse boundary; never surface raw exceptions.
7. Navigation state: category, chosen tool, file collection, active preview, processing selection, and per-tool draft settings have defined lifetimes. Search, history, back/forward, category pages, command palette and Wirl handoff use the same routing contract.

## Execution and verification gates

| Phase | Work | Exit evidence |
| --- | --- | --- |
| 1 | Inventory, architecture, tool classification, baseline captures and measurements | This plan, 87-entry tracker, registry coverage check, baseline measurements |
| 2 | Shared shell, file collection, controls, capability rules, action bar and navigation contract | Component interaction tests, keyboard/a11y and responsive captures |
| 3 | Stage adapters for visual, board, conversion, structured data, media and simple tasks | Real fixtures and preview/error tests per adapter |
| 4 | Individually migrate and inspect all 87 tools, with category owners recorded in tracker | Strict coverage check, per-tool state/output evidence, no unintended legacy shell |
| 5 | Wirl, Studio, global settings, history and native handoff | Real app handoff and repeated-navigation tests |
| 6 | Micro-level processing, state, visual and output audit | Reproductions, regression tests, output readback, light/dark and size matrix |
| 7 | All website pages, navigation, claims, analytics, SEO/AEO/GEO | Final app screenshots, page/structured-data/privacy checks |
| 8 | Rust/Swift/security/dependency/performance/platform/production builds | Native runs, before/after startup/RAM/CPU/package size, macOS/Windows/Linux status |
| 9 | Review staged files, push PR, resolve CI and prepare packages | Green required checks and documented release gate; no publication |

The tracker distinguishes implementation from verification. A shared component change never marks all inheriting tools complete. Each tool needs its own rendered, settings, preview, output and edge-case evidence. `scripts/check-product-coverage.py` reports registry drift and migration gaps; its strict mode is a release gate. Record unsupported native/platform work explicitly rather than guessing. Keep generated outputs offline and staged, validate them before commit, and preserve source files. Do not publish v1.0.0 without explicit user approval.
