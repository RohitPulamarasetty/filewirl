# Filewirl website redesign — review gate, 19 December 2026

## Scope and evidence

The live sitemap listed 49 indexed routes. Each was opened in Chrome at a
1920 CSS-pixel viewport, and its page title, H1, section headings and document
width were inspected. No horizontal document overflow was observed at that
width. This measurement does not prove that individual elements were not
clipped, or that phone/tablet layouts work. User supplied screenshots show
large inner-page heroes, narrow centered prose and excessive unused width.

The GitHub releases listing showed 0.7.0 (pre-release, tag 8b36fb8) and 0.6.0.
The repository VERSION is 1.0.0 but there is no published 1.0.0 installer.
Build claims checks independently match 72 public tools and release 0.7.0.
No new desktop features, release, installers or release workflow are changed.

Design references reviewed: [Linear](https://linear.app) for concise hierarchy
and product-first imagery; [Stripe documentation](https://docs.stripe.com) for
topic navigation and compact actionable sections; [Awwwards gallery](https://www.awwwards.com/websites/)
for card discovery and responsive grid patterns. No code, screenshots or brand
assets from these references were reused. The official Filewirl logo, licensed
Mona Sans font, original product images and asset notices remain unchanged.

## Inventory and change plan

| Route family | Sources and interactions | Findings and changes |
| --- | --- | --- |
| Home | index.html, app.js, demo.css, sample outputs, native Studio screenshots; product tabs, Wirl demo, search/FAQ, OS-dependent CTA | Simplified hero copy and surfaced screenshot provenance; retain the functional published-preview demo and verified sample assets. |
| Features | features.html, features.json, catalogue.js; category filters, text search, keyboard shortcut, live counts, empty state, guide directory | More compact hero; distinct theme surfaces and card borders; guide cards adapt to narrow screens. Catalogue remains derived from published registry. |
| Download | download.html, downloads.json, download.js; platform selector, installer variants and copy commands, loading, failed fetch, no-JS fallback | System-specific requirements and checksum-first instructions; do not imply the development source is the release. |
| About | about.html, creator portrait, social links | Clear project purpose, unchanged creator assets, consistent inner heading scale. |
| Privacy | privacy.html, analytics.js, footer control | Navigable reading layout, measurement off unless chosen, distinguish app and website, remove anonymous claim. |
| 404 | 404.html | Direct explanation and recovery options; no analytics, noindex. |
| Docs | pages.json/content.mjs | Side navigation with real anchors, readable sections and format table, checksum verification before software approval. |
| FAQ | pages.json/content.mjs | Topic navigation, clear security/preview limitation, retain keyboard-native disclosures. |
| Changelog | pages.json/content.mjs | Release timeline cards, linked releases, practical upgrade and issue-reporting guidance. |
| Compare | pages.json/content.mjs | Criteria matrix with linked evidence, Filewirl limitations, responsive comparison cards, remove unverified retention claims. |
| All six competitor detail routes and offline guide | pages.json/content.mjs | Side-by-side editorial layout; correct CloudConvert credit unit; no unsupported retention promise. |
| All 33 task guides | guides.json/guides.mjs | Quick section navigation, consistently sized cards and responsive grid; retain task-specific instructions, formats, limits and FAQ text. |

Shared implementation: styles.css and palette.css, local font, existing official
logo/icon PNGs and ICO, manifest, theme.js, appearance-reveal.js (existing
pointer-origin reveal and reduced-motion fallback), site.js (menu/focus/scroll),
responsive screenshot sets, app.js demo, downloads and catalogue data, static
generators. Existing breakpoints include 359, 380, 420, 480, 520, 560, 620,
680, 700, 900, 980, 1023, 1100, 1180, 1500 and 2000 px; editorial layout
adds 760 px. Desktop sticky navigation turns into in-flow section links on
small screens. Tables use labeled blocks below 620 px; no new dependencies.

### Route-by-route coverage (generated and hand-authored)

- `/` — Hero copy, theme, screenshot provenance.
- `/features` — Compact hero, tool cards, guide discovery.
- `/download` — Release/requirements/checksum guidance.
- `/about` — Purpose and design.
- `/privacy` — Section navigation and analytics disclosure.
- `/404` — Recovery copy.
- `/filewirl-vs-ilovepdf` — section navigation, responsive reading layout, provider evidence and trade-offs.
- `/filewirl-vs-iloveimg` — section navigation, responsive reading layout, provider evidence and trade-offs.
- `/filewirl-vs-smallpdf` — section navigation, responsive reading layout, provider evidence and trade-offs.
- `/filewirl-vs-cloudconvert` — section navigation, responsive reading layout, provider evidence and trade-offs.
- `/filewirl-vs-pdf24` — section navigation, responsive reading layout, provider evidence and trade-offs.
- `/filewirl-vs-freeconvert` — section navigation, responsive reading layout, provider evidence and trade-offs.
- `/offline-file-converters` — section navigation, responsive reading layout, topic-specific content.
- `/compare` — section navigation, responsive reading layout, topic-specific content.
- `/docs` — section navigation, responsive reading layout, topic-specific content.
- `/faq` — section navigation, responsive reading layout, topic-specific content.
- `/changelog` — section navigation, responsive reading layout, topic-specific content.
- `/compress-images` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Compress images).
- `/convert-images` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Convert images).
- `/heic-to-jpg` — section jump links, detail cards, existing task-specific steps, limits and FAQs (HEIC to JPG on Mac).
- `/resize-images` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Resize images).
- `/remove-photo-metadata` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Remove photo location data).
- `/images-to-pdf` — section jump links, detail cards, existing task-specific steps, limits and FAQs (JPG to PDF).
- `/merge-pdf` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Merge PDF).
- `/split-pdf` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Split PDF).
- `/compress-pdf` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Compress PDF).
- `/pdf-to-jpg` — section jump links, detail cards, existing task-specific steps, limits and FAQs (PDF to JPG).
- `/protect-pdf` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Password-protect PDF).
- `/convert-documents` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Convert documents).
- `/excel-and-csv` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Excel and CSV converter).
- `/video-converter` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Video converter).
- `/audio-converter` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Audio converter).
- `/zip-and-7z` — section jump links, detail cards, existing task-specific steps, limits and FAQs (ZIP and 7Z).
- `/unlock-pdf` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Remove PDF password).
- `/organize-pdf` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Rearrange PDF pages).
- `/pdf-to-text` — section jump links, detail cards, existing task-specific steps, limits and FAQs (PDF to text).
- `/watermark-pdf` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Watermark a PDF).
- `/add-pdf-page-numbers` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Add page numbers to PDF).
- `/blur-and-redact-photos` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Blur faces and plates in photos).
- `/watermark-photos` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Watermark photos).
- `/crop-images` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Crop images).
- `/png-to-ico` — section jump links, detail cards, existing task-specific steps, limits and FAQs (PNG to ICO).
- `/epub-converter` — section jump links, detail cards, existing task-specific steps, limits and FAQs (EPUB converter).
- `/convert-presentations` — section jump links, detail cards, existing task-specific steps, limits and FAQs (PowerPoint to PDF or Word).
- `/json-yaml-converter` — section jump links, detail cards, existing task-specific steps, limits and FAQs (JSON, YAML and XML converter).
- `/extract-audio-from-video` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Extract audio from video).
- `/qr-code-generator` — section jump links, detail cards, existing task-specific steps, limits and FAQs (QR code generator).
- `/verify-file-checksum` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Verify a file checksum).
- `/find-duplicate-files` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Find duplicate files).
- `/batch-rename-files` — section jump links, detail cards, existing task-specific steps, limits and FAQs (Batch rename files).

## Comparison evidence (reviewed 19 December 2026)

- [iLovePDF pricing](https://www.ilovepdf.com/pricing) and [desktop](https://www.ilovepdf.com/desktop): limited Basic tier, Premium tools and free desktop reader.
- [iLoveIMG pricing](https://www.iloveimg.com/pricing) and [tools](https://www.iloveimg.com/): limited free processing and optional paid plan; background removal and upscaling listed.
- [Smallpdf pricing](https://smallpdf.com/pricing): limited free downloads, advanced OCR and editing offered on Pro.
- [CloudConvert pricing](https://cloudconvert.com/pricing): 10 daily credits, 1 GB free file limit, five-minute maximum processing time; some conversions require multiple credits.
- [PDF24 Creator](https://tools.pdf24.org/en/desktop): free offline Windows desktop application, including for business use.
- [FreeConvert pricing](https://www.freeconvert.com/pricing): 20 daily free conversion minutes, up to five minutes per file.

Earlier detailed comparisons carry their original review dates. Not every
previous claim was independently retested; removed specific retention periods
rather than represent provider marketing as independently measured behavior.
Competitor pricing can change. The comparison is not a privacy/security ranking.

## Analytics and legal/operational limits

No automatic consent popup. The optional Google tag only loads after an
explicit choice in the footer, respects Do Not Track and Global Privacy
Control, and keeps advertising signals denied. An additional config on
same-page re-grant explicitly suppresses page_view. The configured page
location strips query and fragment and referrer is origin-only. These settings
do not prove that Google's real script or property configuration cannot
collect additional data. Do not enable automatic enhanced measurement
without a separate review. See [Google consent mode](https://support.google.com/analytics/answer/10000067)
and [Google consent management](https://support.google.com/analytics/answer/12329599).
A visit is not affirmative consent; regional requirements vary and an
exemption for this GA4 setup has not been established. The footer approach
sacrifices measurement of visitors who do not choose to opt in.

Before deployment, verify the live property's enhanced measurement,
Google Signals/ads links, retention settings and DebugView. Real live GA
hits have NOT been validated here, and the private property was not changed.
Do not claim legal compliance on the basis of this code review alone.

## Verification and remaining gate

Passed in isolated checkout: fresh production build; check-website (49 pages,
2214 asset/navigation references, official logo intact, 72 tools), discovery,
SEO, domain, claims, content audit (49 pages), SEO metadata/JSON-LD validation
and environment checks (9 builds). JavaScript syntax checks passed.

Local HTTP listen fails with EPERM; browser process launch also fails at macOS
MachPort registration. Direct network commands fail DNS, although the live
Chrome browser could visit the production sitemap, all its routes, and release
listing. No local browser screenshots or new Core Web Vitals scores are claimed.

PR CI adds 400 before/after screenshots (all 49 indexed routes plus error page,
two widths and themes), route audits across Chromium/Firefox/WebKit at 320,
390, 768, 1280 and 1920 px in each theme, and the existing interaction/axe,
analytics and error checks. Review their output and inspect screenshots before
merging. CI must complete; failures must be corrected. Actual downloaded binary
checksums, external link responses, field CWV, Search Console favicon refresh,
real GA4 traffic and current production app screenshot captures remain outside
the evidence obtained here. Existing screenshots are genuine 0.3.0 captures,
now explicitly labeled as an earlier preview. Keep the PR in draft until
rendered verification and any necessary fixes are complete.

## Visual revision after review

The second pass uses a split homepage composition and an explicit, user-controlled
three-scene tour using existing genuine screenshots. It does not autoplay or
download video, pauses on tab selection or when the document is hidden, and
respects reduced motion. The capture is clearly labelled an earlier preview.
The website-only light palette combines warm paper, ink-blue typography and
cool indigo accents; dark uses deep ocean navy, blue highlights and distinct
surfaces. The official logo is unchanged. The footer has four short navigation
groups, a large typeset brand signature, and a theme-specific gradient. All
generated content pages have a centered, complete download panel. Feature
cards use compact content-driven rows instead of fixed tall boxes. The FAQ
action is centered outside its grid, and comparison navigation uses arrows.
Inline prose links retain their accessible visual treatment.

### Product video plan (not a recording yet)

Capture **the actual published 0.7.0 desktop build**, with synthetic sample
files, in both themes. No unreleased UI, private files or mock output.
Storyboard (~24 seconds): 0–4s open Wirl with a sample PNG; 4–9s choose
Convert; 9–13s show the new output alongside its original; 13–19s open
Studio, search for a task and add multiple files; 19–24s show the result and
a final Filewirl title. Use readable on-screen labels and a textual transcript.
Encode silent H.264 MP4 and WebM at 720p/24fps, with an optimized WebP
poster; aim for under 2 MB per theme, no autoplay, preload=none, captions
if narration is added, and native controls. Keep the real screenshot tour
as no-video fallback. Capture and verify on an installed release before
publishing any moving footage; the website does not advertise a fake video.

Rendered revision 2 was inspected in signed-in Chrome at 1920 and 390 pixels:
light and dark themes, home, feature directory, compare, centered CTA and
signature footer. Confirmed no page-level horizontal overflow at the measured
widths and 90px desktop tool cards. The inspection identified a missing visual
space in the hero heading, overly tight footer lettering, cascaded card
underlines, mobile filter clipping and delayed reveal paint. The follow-up
changes restore the line break and space, relax the wordmark type, remove card
underlines, wrap filters and keep content visible. Unversioned CSS and JS now
require revalidation so a cached stylesheet from an earlier deployment cannot
mask a new visual revision indefinitely. The full cross-browser CI remains a
merge gate. Local working-copy changes were applied without touching desktop
code or overwriting unrelated local analytics work.

## Owner-directed visual adjustment

The owner preferred the earlier centered, large headline, original Mona Sans
typography scale, graphite/iris palettes and scroll-enlarging product visuals.
These are restored. The guided-tour frame and playback UI are removed. The
existing screenshot tabs advance every two seconds only when the showcase
is visible; hover, keyboard focus, hidden document, reduced motion and an
explicit accessible pause control stop rotation. The three screenshots remain
labelled earlier preview captures. The compact catalogue, centered end CTAs,
modern gradient wordmark footer, and comparison/guide/editorial improvements
remain. Tablet table rows become labeled blocks and the Wirl demo now requests
only the selected sample output rather than preloading all full-size outputs.
The earlier visual revision notes describe superseded design choices, not the
current design.

## Owner follow-up — 19 December 2026

- Home: retain centered Mona Sans headline and scroll-controlled screenshot sizing; remove re-triggered entrance motion. A decoded previous frame crossfades out in 480 ms, with a 5.6-second reading interval. Pause on hover, focus, explicit pause, background tab and reduced motion. Mobile controls and captions have explicit min-content constraints to address the preceding CI's 320px clipping reports.
- All routes: theme-specific glow, grid and orbit contrast, small hover responses, independent FAQ stacks, no new downloads/fonts or motion dependencies, and a broader high-contrast gradient footer wordmark. Feature icons use a fixed clipped block rather than inline SVG baseline/shadow.
- Compare, six named product detail pages and offline alternatives: Filewirl-first scope, source links, factual feature/status matrix with visible words as well as ticks/crosses; no competitor endorsements. A dash is partial or unlisted; cross denotes a difference in the defined named product scope, not a security allegation. No unreleased features are counted.
- Discovery: 49 canonical routes retained; added explicit last-modified date only for substantially revised homepage/comparison content, clearer machine-readable discovery links, unique descriptions, existing preview crawl exclusion. No ranking guarantees.
- README: shortened header, reduced badges, theme-aware full-width Studio screenshot, download choices moved up, checksum terminal commands in a disclosure; keep licence, platform limits, release text anchors and developer details.
- Verified: website generator, static reference check (49 routes, 2269 references, 72 published tools), SEO/structured-data validation (49 graphs), release claims/content check and JS syntax. Local browser run cannot bind loopback (EPERM); use GitHub Actions for all-width cross-browser audit. Latest prior CI passed release claims, security, three browser/theme route audits and visual-review; the other three browser/theme jobs reported phone hero text/control clipping at 320px. New regressions cover rotation and independent FAQ geometry. New cross-browser run remains a merge gate.


## Font, artwork and interaction refinement

- Root cause: font-display optional could leave the initial page in its fallback face; the later refresh used the cached Mona Sans. The original self-hosted font is now preloaded before CSS on every route and uses swap. The centered headline has a broader measure for its intended two lines. Very slow or failed font requests can briefly show fallback rather than hiding text.
- Feature catalogue: fixed competing 46px SVG / 36px clipping slot, restored square 42px artwork and a modest card lift/icon response; 108px desktop and 96px phone minimum card height. Official operation artwork and catalogue data remain intact.
- Original generated bitmap artwork: transparent metallic orbit with image, PDF-like, waveform and spreadsheet files, used across homepage, Features, Docs, Compare and Download; photographic fire/ember texture in the footer wordmark requested only near footer. WebP variants (16 KB, 38 KB, 41 KB). No animation library, external asset service or decorative SVG dependency. Separate halo and footer tint values by theme. A one-time stepped headline gradient scan leaves actual text readable; reduced-motion keeps typography and artwork still.
- Built-in image generation prompts: photoreal macro flames and embers, molten copper, pale gold, iris-blue and white-hot highlights against charcoal; sculptural brushed-chrome orbit with frosted-glass and metal file sheets, photo thumbnail, PDF-like sheet, waveform and spreadsheet grid, transparent background. Original artwork; official logo unchanged.
- Verification: static links/assets, 49 canonical routes, 49 schema graphs, content and release claims passed; 72 published tools remain. Browser regressions cover first-navigation font, desktop two-line headline, square icon geometry and hover feedback. Local server denied loopback by sandbox; remote CI and preview remain merge gates.

Deployed preview validation: all 49 routes loaded in Chrome at 390px in both
themes (98 route/theme observations); each had its main heading and one font
preload without page-width overflow. Desktop screenshots verified the centered
two-line original type, 42×42 SVG and icon slot, 108px cards, new artwork,
footer fire texture and matrix. Tablet Docs and 320px homepage also fit.
First-frame inspection identified delayed CTA visibility from the old hero fade;
it is removed while retaining the headline scan. Removed doubled catalogue
group spacing, enlarged the phone footer signature, and added a narrowly scoped
keyboard focus correction for the prior WebKit offscreen-link report.

The preceding WebKit dark run timed out on a different guide while waiting for networkidle during the reduced-motion pass. That pass now waits for document load and font readiness, then performs the same animation/visibility probes; the main route audit still checks network and console errors.
