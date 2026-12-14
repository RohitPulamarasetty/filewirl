# Studio and Wirl UI verification

Audit of 2026-12-14 on one Mac (Apple silicon, macOS), Chromium 1255 headless
shell through Playwright 1.65.1, against the built Studio frontend
(`apps/studio/dist`) with IPC test doubles (`scripts/studio-doubles.mjs`).
Screenshots are review material and were kept outside the repository.

The evidence comes in three kinds and they are not interchangeable:

1. **Automated browser-contract checks**: scripted assertions in a browser with
   the native side replaced by doubles.
2. **Real screenshots of the running UI**: the actual Svelte pages in a browser,
   looked at by a person (the auditor), with the native side doubled.
3. **Not run**: anything that needs the packaged app, the Swift host, another
   operating system or a real file manager.

## What was run

| Check | Result |
| --- | --- |
| `npm ci` in `apps/studio` and `website` | installed, 0 vulnerabilities |
| `npm run check` (svelte-check) | 210 files, 0 errors, 0 warnings |
| `npm run build` | built (chunk-size advisory only) |
| `node scripts/check-wirl.mjs` | passed (Chromium); now also covers ring sizes, failure recovery, unreadable files and Stopped (see below) |
| `node scripts/capture-ui-audit.mjs` (5 window sizes 360x640 to 1920x1080, light and dark, 1x and 1.4x interface scale, 26 pages, reduced motion) | 390 screenshots, 0 layout findings (page overflow, clipped text, controls outside the window, targets under 24 px) |
| Own capture, 900x600, 1280x800 at device scale 2, 1920x1080, light and dark, reduced motion | 120 screenshots, 13 scenes each (home, search, empty search, image/PDF/utility/audio/document categories, convert/compress/resize/organise tool pages with settings, History, Settings top and scrolled) plus progress, success, partial failure and error states |
| axe-core (WCAG 2.0/2.1/2.2 A and AA tags) on home, tool page, Settings and About, light and dark, 1280x800 | 0 violations (includes real colour-contrast computation) |
| Keyboard on Studio | Tab walks skip link, sidebar, Collapse, update notice, search, chips, Choose files, tool cards in reading order; 200 further Tabs leave the page (no trap); every one of the first 40 stops had an outline or ring; Ctrl+K opens the palette and Escape closes it; Escape closes About |
| Reduced motion | with `reduce`, no animation is running on Home; with no preference only the 18 s `home-drift` background runs |
| Wirl screenshots | rings of 1, 2, 3, 5 and 6 positions at 420 px (1x and 2x) and 630 px (2x), light and dark; long file name; running; partial failure |
| Wirl animation timing (motion on) | the disc fades in over 220 ms; segments stagger in (30 ms per position, 340 ms each); everything finished by about 490 ms (Web Animations `endTime`) |

The "Own capture" script and its helper checks lived outside the repository.
`scripts/capture-ui-audit.mjs` and `scripts/check-wirl.mjs` are in the
repository and reproduce the first and the Wirl parts.

## Defects found

| # | Defect | Where | Status |
| --- | --- | --- | --- |
| 1 | A ring with one action (only **More tools**, which is what a selection with no quick actions, or unreadable files, produces) drew its icon and label at the centre of the ring, under the hub, so the ring showed a plain full-colour band with no name. Visible in the 1-position screenshots; a new assertion that every label clears the hub failed before the fix (radius 5 against the 90-unit hub) | `apps/studio/src/Wirl.svelte` `anchor` | Fixed: the label now sits at the top of the band |
| 2 | The image preview zoom slider was 22 px tall, under the 24 px WCAG 2.2 target size; the audit script skipped range inputs so it never reported it | `apps/studio/src/design.css`, `scripts/capture-ui-audit.mjs` | Fixed: 24 px, and the audit now measures sliders |
| 3 | At 900x600 the Convert images page keeps the preview mostly below the fold: the file strip, "Hide files" row and heading use about 220 px before the image, so the left pane scrolls | `App.svelte` layout | Observed, not changed (needs a design decision, and "Hide files" already collapses it) |
| 4 | At 900x600 the sidebar's category list ends mid-item ("Video" is half cut) with no fade or scroll cue, hiding Video, File utilities and History until scrolled | sidebar | Observed, not changed |
| 5 | In the Wirl running and finished views the ring is an empty band, so the window looks hollow around the hub | `Wirl.svelte` | Observed, not changed (a design choice; the hub carries the message) |

Looked at and found fine: Home, search results and the empty-search state in both
themes; every category page; the tool settings panels; Settings (tabs wrap to two
rows at 900 px without clipping); the translucent top bar (a frosted design, not
an overlap bug); progress, partial-failure and error banners; dark-theme
contrast; focus rings; high-DPI rendering at 2x.

A home-made contrast estimator written for this audit produced mostly false
positives on `color-mix` backgrounds and was discarded; the contrast conclusion
rests on axe-core only, and only for the four screens listed.

## Wirl behaviour verified (browser contract)

`scripts/check-wirl.mjs` asserts, in light and dark with reduced motion:

- Only real positions are drawn; blank positions are never drawn.
- Rings of 1, 2, 3, 5 and 6 positions (zero to five actions plus More tools): one
  wedge per position, each label sits at the middle angle of its wedge, labels
  clear the hub and are not covered by it, the last number key opens Studio.
- One ring for all: a single SVG band divided into wedges, not separate buttons.
- Arrow keys wrap around the visible positions; number keys follow the visible
  order; Escape closes; the focused action is named in the hub.
- A failing action returns the ring with the reason in an alert and puts focus
  back on the failing action; unreadable files say so and still offer More tools;
  a cancelled run reads "Stopped" and keeps the count; Hide closes the window and
  the run continues.
- axe-core reports no violations for the ring, the result view, a ring of each
  size and the unreadable-files view.
- Studio's `accept_handoff` keeps the order of the files, selects the PDF tool
  for PDFs, and Studio's Settings still work after a hand-off.

## Not verified here

- The packaged Studio and the Swift menu-bar host were not launched. No
  screenshot of the real macOS wheel, Settings window or status panel exists in
  this audit. The Swift unit checks in `apps/macos` were not run.
- Windows and Linux: nothing was run. The transparent frameless window, tray,
  Explorer and file-manager menus, mixed-DPI monitors and Wayland placement stay
  CI-screenshot-only or open.
- Real drag and drop, native file choosers, system notifications, VoiceOver,
  Narrator and Orca.
- Real open and close timing of the native window: only the in-page animation
  was measured. The page has no close animation; the native side destroys or hides
  the window.
- WebKit and Firefox: only Chromium was run for this report.
