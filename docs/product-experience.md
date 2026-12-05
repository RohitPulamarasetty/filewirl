# Product experience

Studio, the website and native Wirl retain the official logo, Mona Sans font,
existing semantic palette and third-party notices. Processing remains local;
UI state holds opaque file IDs rather than host paths.

## Studio workspace

Home shows one section per file family (Images, PDF, Files), each with a link
into that family's page, and its filter chips choose a family. Family pages
group their tools into subgroups: Images into convert and compress, edit,
create and privacy; PDF into arrange pages and optimise and protect. Home
search covers every implemented operation by title, format and common
intentions. Unsupported file families are not Studio navigation entries.
Favourite and recent collections persist locally; Home search and filters
survive a visit to a tool. Images dropped on Home open the image tools; PDFs
dropped on Home (or a Finder Open of PDFs) open Organise PDF pages with those
documents; a mixed drop is refused with an explanation.

Back/Forward buttons, Alt+Left/Right and Command/Control+[ / ] restore the
visited tool and its processing settings. History is bounded to 40 entries and
lasts for the session. Files and results remain shared across workspaces.
History does not resurrect removed files or undo processing. The image PDF,
animation and checksum workspaces retain their existing independent state.

At desktop widths, navigation, file and settings panels support drag resizing,
arrow-key adjustment and double-click/Home reset. Width preferences are stored
locally and constrained by the available layout. Under 1101px, files become a
horizontal filmstrip. Under 641px, the workspace stacks vertically. File rows
support selection for removal and ordering with drag or explicit move buttons.
Removing a row removes it from future batch submissions; it never deletes the
source on disk. Thumbnails load when visible.

The canvas supports continuous 10–800% zoom, editable percentages, Fit, actual
preview pixels, drag panning, arrow-key panning, +/−, 0 (Fit), 1 (actual preview
pixels), and Command/Control-wheel zoom. Trackpad pinch uses the browser's
modifier-wheel delivery where available; physical device acceptance is still
required. Side-by-side views share zoom and normalized pan. A before/after
reveal is offered only for matching image dimensions, to avoid stretching
cropped or resized output. Previews remain bounded to 2048px; export reads the
original. Actual preview pixels do not imply full-resolution source inspection.

Watermark uses Text/Image/Both modes and a keyboard-operated nine-position picker that maps directly to the processing anchors. The export area remains visible while image settings scroll. Focus preview hides
secondary panels. Tool-specific edit controls start open, and output controls
stay in an export disclosure. The full editor retains compound editing. The
searchable operation picker and collection menu use a shared keyboard-operated
combobox; other form controls retain native semantics with shared styling.

## Design system, interface scale and local history

`apps/studio/src/design.css` holds the Studio tokens (type, spacing, radii,
elevation, motion) and the shared control styles for both themes; reduced
motion zeroes transition durations. Operations use one coloured tile family,
`OperationIcon.svelte`, which `scripts/sync-website-tools.py` also renders for
the website catalogue. Navigation glyphs stay monochrome. Home groups tools
into intent shelves; search requires every word to match and otherwise falls
back to ranked partial matches.

Settings groups common choices first (theme, interface size, where copies
go, history, Wirl) as labelled rows; keyboard shortcuts sit in a collapsed
section. Command/Control 1–5 open Home, Images, PDF, File utilities and
History in sidebar order.

Command+ / Command− / Command 0 on macOS, and Control on Windows and Linux,
scale the whole interface between 75% and 200% using native webview zoom
(CSS zoom only in a plain browser preview). The shortcut is handled in the
capture phase, accepts Shift+= and keypad keys, persists locally and never
changes canvas zoom. Settings offers the same control. On macOS the View menu
lists Zoom In, Zoom Out and Actual Size with the same shortcuts; menu commands
reach the page through a native channel, and a menu command that follows the
same key press within 250 ms is ignored so a shortcut never applies twice.

History is stored natively in `history.json` in the app data directory,
written atomically and bounded to 500 entries, with 7/30/90/365-day or
until-cleared retention and an off switch. The renderer receives names,
sizes, folder names and availability, never host paths. Image jobs and image
PDFs are recorded; animation frames and checksums are not yet. Removing or
clearing entries never deletes outputs. Smoke runs do not read or write it.
Open and Show in folder use `open`/`open -R` on macOS, Explorer on Windows and
`xdg-open` (containing folder) on Linux; only macOS has been runtime checked.

## Native Wirl

The existing opt-in drag activation preference is preserved. Wirl supports arrow
selection, Return, Escape, and number keys corresponding to the visible action
order. Keyboard selection posts accessibility focus notifications. The native
menu-bar Open Studio action remains available. These changes do not establish
physical Finder-to-Wirl dragging, multi-display acceptance or VoiceOver quality.

## Website and discoverability

`website/site-config.json` supplies the production origin. The preparation script
creates canonical, social and structured metadata, robots.txt and sitemap.xml.
Vercel preview builds use noindex and remain crawlable so the directive can be
read. The generator stages to a fresh output directory and refuses to overwrite
an existing build directory. The deployment redirects /index.html to /.

The feature directory has readable current-source tool content before scripts
run, plus client search and filters. The core-generated Studio registry supplies
this fallback, supported input formats and shared operation vectors. Run
`python3 scripts/sync-website-tools.py` after changing the registry. Planned
features retain explicit availability labels; source capabilities are not
promoted to capabilities in the older published preview. llms.txt is a factual
reference, with no claimed ranking effect. JSON-LD contains no invented ratings.

## Verification

The source passed Svelte/TypeScript checks without warnings. Chromium checks ran
at 1160, 760 and 360px in both themes; WebKit ran at 1160 and 360px. The final
laptop rail adjustment was checked in Chromium at 1160/360 and WebKit at 1160.
The suite also probes 320, 480, 600, 900, 1920 and 2560px layouts. Open comboboxes,
placement radios, navigation, crop, compression, export forms and comparison
views passed automated WCAG A/AA checks. This does not establish a manual
assistive-technology audit.

All 249 native geometry, availability, activation, keyboard and compression
checks passed. The real Studio/IPC/worker regression passed for static formats,
SVG, GIF frames, ICO, crop/resize, colour, text/image watermarks, metadata,
palettes, output folders/naming, byte targets, checksums and cancellation/close
cleanup. Independent Pillow/Chromium/PDFKit decoders verified exported files.
The final bundle separately passed native image-to-PDF creation and cleanup.
Original hashes and activation/appearance/login preferences were preserved.
The ad-hoc-signed local bundle was installed with staged verification and
rollback support. Developer ID distribution signing remains outside this work.

Website checks cover both pages at 320, 390, 1440 and 2560px in both themes,
plus touch, keyboard, appearance, search and download events. The public Mac
preview download answered HTTP 200. JSON-LD shape, canonical URLs, sitemap,
readable tool content and isolated preview noindex builds passed local checks.
Final isolated Lighthouse runs scored 99 performance on both pages, 100 in the other three categories, with 0ms total blocking time. Across all runs, Lighthouse varied with local concurrent work; measured performance ranged
from 77–99, with accessibility/best-practices/SEO categories scoring 100. The
Features layout shift fell from 0.128 before reserved category controls to
0–0.02 in subsequent runs. These are local lab observations, not field results
or proof that every accessibility issue is absent.

The homepage product image was captured from the actual installed macOS window,
converted by ColorSync into a fresh sRGB copy, and encoded losslessly by the
Filewirl engine with metadata removed. No personal files appear in the capture.
The website deployment is prepared but intentionally unpublished at the user's
request. Repository description, topics and homepage were updated separately.

## Verification of the redesign milestone

Chromium UI contracts passed at 1160, 760 and 360px in both themes, including
interface-scale shortcuts, the Settings scale control and History (record
contents carry no paths or session tokens, search, reveal, reuse, remove,
clear, off switch) with axe WCAG A/AA checks. Native history store unit tests
(5) passed. The rebuilt ad-hoc-signed bundle passed all 43 native Studio
IPC/worker regressions and was installed with staged verification. Physical
Command +/− in the native window was not verified: the window was on a
separate Space while a full-screen app was active, so keystrokes could not be
delivered. WebKit, Windows and Linux runs were not performed for this milestone.

## PDF page tools

The PDF category (sidebar, Home shelf and catalogue search) opens one workspace
in nine modes: Organise pages, Merge, Split, Extract pages, Rotate, Compress,
Protect, Unlock and Properties. Documents arrive through the native chooser or
a drop on the window and are inspected in the engine worker; the renderer sees
ids, names, page sizes and document details, never paths or passwords. Edits
are page runs (`document`, `first`, `last`, `rotate`) so long page orders stay
inside the 64 KiB worker request. The tool switcher sits in the breadcrumb, and
chosen documents stay loaded while switching modes.

Page cards show real thumbnails drawn by the worker as they scroll into view,
eight at a time, with added rotation applied on screen. Pages are selected by
click, Cmd/Ctrl-click and Shift-click or by typing page numbers, moved together
by pointer drag with insertion markers or by keyboard, and every edit can be
undone and redone (Cmd+Z, Shift+Cmd+Z). Double-click or Space opens a larger
preview that pages with the arrow keys. Reordering uses pointer events rather
than HTML drag and drop, which is unreliable in WebView2 when native file drops
are enabled.

Compress offers Recommended, Smallest, High quality and Lossless. Picture
levels re-save eligible images as JPEG at a bounded size and keep the original
whenever re-saving would not save at least 10%. The result card compares the
original and new sizes and says plainly when a PDF was already compact.
Protect writes AES-256 encryption with optional print and copy restrictions
under Advanced; Unlock saves an unprotected copy using the password the person
enters. A locked document asks for its password in place; the password stays in
the native process for that session and is never stored or recorded.

Limits: results that keep every page of one PDF keep its bookmarks, forms, tags
and attachments; partial or merged results do not. Pictures with masks, colour
keys or unusual colour spaces are not re-saved. Release-build rendering speed,
native PDF drops and the installed-bundle runs have not yet been verified.

## Remaining work

This is a foundation and workspace milestone, not completion of the full product
specification. Free-position/rotatable watermark handles, settings undo/presets,
large-batch virtualization, resizable specialized PDF/animation workspaces,
modern image codecs, assembly/splitting and offline AI remain future work.
Native Finder gestures, assistive technology and full-resolution inspection
need further acceptance. Website indexing requires verified production delivery
and Search Console ownership; local checks do not establish field Core Web Vitals.

## Search

One offline search engine (`apps/studio/src/search.ts`) serves Home, the
category pages and the sidebar (⌘K / Ctrl K, Enter opens the best match). It
matches titles, registry keywords, input formats and an everyday-word synonym
table, tolerates typos (Damerau–Levenshtein, one edit for 4–5 letters, two
from 6) and partial words, and steers between image and PDF tools from words
such as “photo” or “pages”. Requests it understands carry settings that the
opened tool shows before anything runs: “png to jpg” opens Convert images
saving as JPEG, “below 100 KB” opens Compress images with that limit, “50%”
or “1080 px wide” opens Resize images. Formats and categories that are not
implemented yet (HEIC, AVIF, video, audio, documents, archives) produce a
short explanation instead of an empty list. Page requests such as “remove
pages 3 to 5” open the PDF organiser; nothing is removed until the user saves.
`scripts/check-search.mjs` holds the relevance contracts.
