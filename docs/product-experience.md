# Product experience

Studio, the website and native Wirl retain the official logo, Mona Sans font,
existing semantic palette and third-party notices. Processing remains local;
UI state holds opaque file IDs rather than host paths.

## Studio workspace

Home is built for discovery rather than listing every operation: a
prominent search (“What would you like to do?”), a universal drop target
with one Choose files button, six popular tools across images and PDFs,
favourites when there are any, the implemented file families with their tool
counts, and the three most recent History entries (repeatable in one click).
All tools is the complete, filterable catalogue: one section per family
(Images, PDF, Files) with search, family chips and All/Favourites/Recent
collections; family pages group their tools into subgroups. Unsupported file
families are not navigation entries. Favourites and recent tools are one
local store shared by Home, the catalogue and search.

Home opens with a hero: an “Offline · Private · Free” badge, the question
“What would you like to do?”, a one-line promise, the prominent search and
example requests (“png to jpg”, “compress under 200 KB”, “merge pdfs”…) that
fill the search so the matching tool shows first. Below it an illustrated drop
zone lists the supported file types (HEIC on macOS only), then popular tools
with their descriptions, favourites, file-type cards with tool counts and
examples, recently used runs with “Use again”, and three promises: works
offline, originals untouched, private history.

Choose files and drops on Home accept images or PDFs. Images open the image
category with “Suggested for these images” (compatible quick actions chosen
by file count: compress, convert, resize, crop for one image; combine, images
to PDF and batch tools for several) above every compatible tool. PDFs open
Organise PDF pages with those documents. A mixed choice or drop is grouped
by type instead of refused: images open with their suggestions, PDFs from the
same selection wait behind an “Open PDFs” button, and unsupported files or
folders are named as left out. Only files with no supported type at all are
refused, with an explanation. Studio does not offer combined image-and-PDF
operations yet, so none are suggested. Opening the PDFs keeps the image
selection for when the user returns to image tools.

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
the website catalogue. Navigation glyphs stay monochrome.

Settings groups common choices first (theme, interface size, where copies
go, history, Wirl) as labelled rows; keyboard shortcuts sit in a collapsed
section. Command/Control 1–5 open Home, Images, PDF, File utilities and
History. Command/Control K focuses Home search on Home and opens the search
palette everywhere else; the sidebar Search entry opens the same palette.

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

Search is deterministic and offline: no model, service or network. One engine
(`apps/studio/src/search.ts`) serves Home, the ⌘K / Ctrl K palette and the
All tools catalogue. A request is normalised (case, accents, apostrophes,
“jpeg xl”, “kilobytes”, number words, “iPhone photo” → HEIC), split into
words with light plural stemming, then matched against titles, registry
keywords, input formats and an everyday-word synonym table. Typos are
tolerated (Damerau–Levenshtein after folding sound-alike letters such as
z/s and c/k: one edit for 4–6 letters, two from 7), as are prefixes and extra
words; generic verbs such as “make” or “convert” only count when nothing more
specific was said, and batch words (“bulk”, “several”) apply to every tool.
A word that matches few tools weighs slightly more than one that matches many.
Words such as “photo” or “pages” steer between image and PDF tools; a family
word alone (“pdf”) is not enough to list a tool, and weak coincidental matches
are pruned. Format words may be plural (“jpgs”), reversed (“icon from png”) or
named as the result (“make it an AVIF”, “a JPG version”).

With files selected, tools that open their formats rank first; other results
stay findable and say “Doesn’t open the selected files”. HEIC is understood as
a macOS capability: on other platforms search explains instead of offering it.

Understood requests carry settings that the opened tool shows for review,
never runs: “png to jpg” and “heic jpg” (Convert images, JPEG), “under 100
KB” (Compress images, target size), “1920x1080” (Resize to fit), “50%” or
“1080 px wide”, “3x3 instagram grid” or “nine pieces” (Split image grid),
“combine photos vertically” or “collage” (Combine images arrangement), and
“delete pages 2 to 5” (Organise PDF pages with those pages selected; in
Organise, numbers are positions on the combined page board). Work Filewirl
does not do yet — video, audio, Office documents, archives, data formats,
OCR, QR codes, background removal, upscaling, PDF editing and conversion,
signing, batch renaming, duplicate finding — gets a short honest notice, the
closest working tool where one exists, and otherwise links to browse a
family. Each outcome carries a confidence; low-confidence requests suggest
families instead of guessing.

Home's search and the palette also list pages (Settings, History, All tools,
each category). A page named exactly, or matched when no tool is clearly
meant, leads the results; otherwise pages follow the tools.

The palette is a modal dialog (focus returns where it was on Escape) holding
an ARIA combobox: arrows move, Enter opens, results highlight matched words,
the first high-confidence result is marked Best match, at most seven results
show with “Show all N matching tools” leading to All tools, and empty
searches list recent, favourite and popular tools plus pages to go to.
`scripts/search-corpus.mjs` holds 320+ realistic requests (misspellings,
informal wording, word order, units, page ranges, unsupported work); every one
must pass. `scripts/search-heldout.mjs` holds requests written without running
them and never used for tuning: a miss is fixed by generalising search and
adding a different phrasing to the corpus, and once a round has been used to
diagnose search it moves into the corpus and a new unseen round replaces it.
`scripts/check-search.mjs` reports, separately for each set, top-1 and top-3
accuracy, confidently wrong results, recognition of unsupported requests,
settings accuracy and p50/p95 latency. Measured on held-out round 3 at first
run: top-1 75.0% (42/56), top-3 82.1% (46/56), 3 confidently wrong of 67,
unsupported recognised 90.9% (10/11), settings 100% (7/7); minimum rates just
below these catch regressions. Scale is checked over 5,000 generated tools
that are genuinely different capabilities (audio, video, archives, documents,
spreadsheets, data, fonts, 3D, maps, subtitles, mail, each with its own verbs,
formats and qualifiers): today's tools must stay in the top three for 90% of
the corpus, and p95 latency must stay under 60 ms (about 36 ms measured on an
Apple-silicon Mac, about 0.5 ms over today's catalogue).

## Layout audit

`scripts/capture-ui-audit.mjs OUTPUT_DIR` screenshots Home, All tools, each
category, History, Settings and the Convert, Compress, Resize, Crop,
Watermark, Combine, Split, GIF frames, Metadata, Adjust colours, Images to PDF
and Organise PDF workspaces at 360 × 640, 640 × 720, 1280 × 800, 1680 × 1000
and 1920 × 1080, in light and dark, at 100% and 140% interface size (emulated
as native webview zoom: a smaller CSS viewport at a higher pixel ratio). It
reports sideways page scrolling, clipped labels, controls outside the window
(unless inside a sideways-scrolling strip) and pointer targets under 24 × 24
px. The output folder must be outside the repository; screenshots are review
material. IPC doubles stand in for the native side, so it audits layout only,
and the screenshots are reviewed by eye as well. The first full run found
reorder arrows overlapping file names, 12–22 px controls (file-list buttons,
text links, swatches, PDF page actions, disclosure summaries), Combine
scrolling sideways at 360 px and 140%, and a clipped catalogue placeholder;
after the fixes it reports no findings.
