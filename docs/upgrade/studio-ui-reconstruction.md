# Studio UI reconstruction: status

Branch `app/product-overhaul`. Pre-change snapshot: `refs/backup/pre-ui-reconstruction-2026-12-20`.
This file records what is built and what is not. It is updated with each change; nothing here is
marked done on the strength of a route rendering.

## Decisions

| Area | Choice | Why |
| --- | --- | --- |
| Sans typeface | Geist Variable (`@fontsource-variable/geist`, OFL-1.1) | Tuned for UI sizes, tabular numerals, no stock "AI" look; Anthropic's frontend-design guidance advises against defaulting to Inter. Self-hosted, bundled by Vite, so first launch needs no network. |
| Mono typeface | Geist Mono Variable (OFL-1.1) | JSON, hashes, version, technical metadata. |
| Palette | Indigo `#4654D8` (light), periwinkle `#A0ABFF` fill (dark); navy ink; cool off-white canvas; category accents are cues only | Refined starting values from the brief; text contrast checked by axe. |
| Motion | Native CSS transitions, keyframes, Svelte; FLIP where layout moves | No animation library is justified. Three.js is not used. |
| Skills | Anthropic `frontend-design` and `sveltejs/ai-tools` guidance, read only | No third-party install scripts were run. |

## Architecture

- `src/ui/tokens.css` is the single token source (type, space, radii, elevation, motion, category
  accents, both themes). Legacy `--fw-*` names stay as aliases so unmigrated screens follow it.
- `src/ui/base.css` typography, scrollbars, focus ring, canvas.
- `src/ui/shell.css`, `src/shell/Sidebar.svelte` navigation rail (expanded, compact, drawer).
- `src/pages/Home.svelte` + `ui/home.css`; `ui/catalog.css` (All tools); `ui/about.css` (About pane).
- Loaded last in `main.ts`, so they win over the legacy `style.css`/`design.css`/`premium.css` layers,
  which are being retired screen by screen.

## Checklist

| Item | State |
| --- | --- |
| Tokens, fonts, light and dark themes | Built |
| Navigation rail: expanded, compact with tooltips, animated width, active marker, drawer under 850 px | Built |
| Home dashboard (search, drop, continue, tools, browse by type) | Built |
| All tools: compact cards, grid/list toggle | Built |
| About as a pane with real version, update panel, licenses | Built |
| Settings: section named "Files and output" | Renamed only; layout still the earlier version |
| History | Not rebuilt (earlier version inherits tokens) |
| Top bar / breadcrumb | Restyled only; still inline in `App.svelte` |
| Universal tool workspace components (ToolHeader, FileTray, SettingsPanel, ActionFooter...) | Not extracted; the existing workspaces inherit tokens |
| Video, audio, document, spreadsheet, data/editor, archive specialised views | Not rebuilt |
| Virtualised file list for hundreds of files | Not done |
| Tool definition schema for future tools | Not done (registry JSON is unchanged) |

## Known limits

- `App.svelte` is still the 3,500-line controller for the image tools; extracting it is the next
  structural step and was not attempted here to avoid regressions in processing flows.
- `scripts/check-home.mjs`: the final step (Resize settings summary text) times out. Not yet shown to be
  unrelated to this work; compare against the backup ref before release.
