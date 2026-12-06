# Filewirl implementation roadmap

Filewirl is an offline desktop toolkit. This roadmap separates verified tools
from the remaining work; the website catalogue records availability per tool.
The [capability matrix](capability-matrix.md) records implemented routes, missing
operations, platform evidence and remaining acceptance. Resource guards and format checks protect originals and keep jobs cancellable.
They are not account, subscription or usage quotas.

## Implemented

- Static JPEG, PNG, WebP, TIFF, BMP, ICO and GIF routes with explicit format,
  colour, transparency and metadata policies.
- Lossless WebP plus explicit lossy RGB quality controls; JPEG/WebP byte targets,
  quality ranges, measured previews and explicit downscaling; PNG encoding effort.
- Batch resize, crop, rotation, flips, canvas, borders, adjustments and text or
  image watermarks. Folder exports, naming templates and collision-safe copies.
- Colour-managed previews, measured trial encodes, original/result comparisons,
  metadata inspection and selected retention, and palette extraction.
- Self-contained static SVG input through the same image pipeline, with
  external resources disabled, bounded XML/rendering and a bundled-font policy.
- GIF timing inspection, selected-frame PNG export and complete frame folders.
- Mixed supported images to combined or individual PDFs, page ordering and rotation,
  standard/custom/image-sized pages, fit/margins/alignment, grids and page numbers.
  Lossless sRGB image storage or explicit JPEG quality; source EXIF/GPS omitted.
- Combine images into rows, columns, grids and labelled contact sheets with a
  live preview that uses the writer's geometry, from Studio, the CLI and Wirl.
- Split one image into an even grid or fixed-size tiles, published as one new
  folder after every tile is verified, from Studio and the CLI.
- Enhance images (sharpen, edge-preserving noise reduction, auto levels) and
  print resolution (DPI) for JPEG/PNG output.
- Documents, e-books and slides: DOCX, ODT, RTF, Markdown, HTML, text, EPUB,
  PPTX and ODP converted through one structured model to PDF, DOCX, ODT, HTML,
  Markdown, text or RTF; documents combined; embedded media extracted.
- Spreadsheets: Excel, ODS, CSV and TSV converted with typed values, workbooks
  combined, and CSV files merged, split and cleaned.
- Data and text: JSON, JSON Lines, YAML, TOML, XML, CSV and TSV conversion,
  formatting and minifying with read-back validation; encoding repair; Base64.
- Archives: ZIP, TAR and TAR.GZ creation, safe extraction and repacking.
- Audio: pure-Rust decoding and processing (trim, join, gain, normalise, fades,
  channels, resampling) with WAV everywhere and FLAC, AAC, ALAC, AIFF and CAF
  through macOS's encoder. Video: re-encode, resize, compress and trim with
  macOS's video engine, and soundtrack export. Studio opens all of these in a
  Files workspace with per-family catalogues and search.
- Streaming SHA-256 verification.
- macOS menu-bar Wirl and Finder Service, separate on-demand Studio,
  cancellation and safe close, native appearance, login-start settings and
  optional experimental Hold Shift and Automatic drag modes. Wirl ranks a
  short set of quick actions per selection (favourites and use count stay
  local), opens a format/quality menu, merges, compresses and exports PDFs,
  makes PDFs from images, encodes with quality presets (Balanced by default),
  reports results in a dismissible status panel and offers first-launch setup
  that requests only Files & Folders consent and an optional login item.
- Discovery-first Studio Home, an All tools catalogue, a ⌘K / Ctrl K search
  palette and deterministic offline search that understands everyday
  requests, formats, sizes, dimensions, grids and page ranges, with a
  160+ request regression corpus. Home's Choose files accepts images or PDFs
  and suggests next steps for what was chosen.
- Grouped searchable navigation, compact sidebar, Settings,
  progressive image/export controls, workspace shortcuts and
  reduced-motion-aware transitions.
- A static website with interactive prepared samples and availability filters.

## Complete the image family

1. HEIC/HEIF through Windows WIC and Linux libheif backends, and camera RAW,
   enabled only where the installed codec supports the exact bit depth, colour
   space and image cardinality; then lossy JPEG XL and samples deeper than
   8 bits through the whole pipeline. AVIF, JPEG XL and JPEG 2000 decoding,
   HEIC/HEIF decoding and encoding on macOS, still AVIF output and lossless
   JPEG XL output are in place.
2. Animated-image editing and export with timing, loop and disposal preservation.
   Static operations must never silently discard animation.
3. Collage templates, sprite sheets and meme captions.
4. Optional local background removal and upscaling, after model provenance,
   distribution terms, quality, memory and cancellation are verified.

## Extend the toolkit

1. PDF page operations, previews, image export (PNG/JPEG at 36–600 ppi, done
   in source builds), text extraction, password handling and compression. Validate page content, forms, links and
   rendering. Genuine redaction requires content-removal verification.
2. Audio and video beyond macOS's encoders: MP3/Ogg/Opus output, GIFs and
   thumbnails from video, MKV/WebM output, and the Windows and Linux engines in
   the [cross-platform plan](cross-platform.md).
3. Document fidelity: images, styles and page layout in conversions, embedded
   fonts for non-Latin PDF text, legacy .doc/.ppt input, and OCR with explicit
   language requirements and recognition limits shown in previews.
4. ~~7z, encrypted ZIP, BZ2/XZ and safe bulk naming~~ (done). RAR stays out unless an open-source decoder appears.
5. Typed presets and repeatable workflows, then explicit opt-in watch folders.
   Every automation should use the same validated operations as Studio and Wirl.

## Desktop and release acceptance

- Exercise Finder dragging, login-start approval, native file permissions,
  keyboard navigation and assistive technology independently of processing tests.
- Verify Windows and Linux native integration before declaring desktop support.
- Keep one installed application. Stage and verify replacements before removing
  prior copies; prune only recognized development bundles from explicit build
  directories. Keep dependency caches separate from app installations.
- Package full dependency notices. Sign and notarize release artifacts, verify
  downloaded hashes and publish installers only after runtime acceptance.
- Add operations to Wirl and mark catalogue entries as working only after their
  actual engine path passes output, cancellation and original-preservation checks.

## Current status and next steps

Updated at the end of each milestone so the next session starts from facts.

### Milestone tracker

Verification levels, lowest to highest: **implemented**, **unit-tested**,
**browser-stubbed** (Studio in a browser with native calls stubbed),
**real-app** (the installed macOS app driven by hand or automation),
**cross-platform**, **production-ready**. A row claims only the level it has
reached. Platform: macOS, Windows, Linux (core tests run on all three in CI).

| Milestone | Priority | Status | Verified | Branch / PR | Remaining | Blockers |
|---|---|---|---|---|---|---|
| Spreadsheet engine, sheet/encoding/delimiter settings, table preview | P0 | Merged | unit-tested, browser-stubbed | #42 | Real-app run | none |
| Edit a table (`sheet-edit`) | P0 | In review | unit-tested, browser-stubbed; bundled worker run against real files (preview, edit, original untouched) | #45 | Drive the Studio window by hand (clicks need full-screen control, not granted), column reordering UI | none |
| Website redesign | P0 | In progress | n/a | session `website-redesign` | Light/dark screenshots after Studio redesign | Studio redesign |
| Feature-gap matrix and missing tools | P0 | In progress | n/a | session `feature-gaps` | OCR, background removal, video-to-GIF, thumbnails, barcodes | model/dependency choices |
| Update infrastructure and onboarding | P1 | In progress | n/a | session `updates` | Signing and notarisation | Developer ID and update-signing keys from the owner |
| Branch review, README, repo metadata | P1 | In progress | n/a | session `repo-hygiene` | Deployment record cleanup | none |
| Studio UI/UX overhaul (shared components, settings, results, Settings/About, Wirl) | P0 | Not started | n/a | none | Everything | none |
| Windows and Linux apps | P2 | Not started | core tests only | none | Installers, platform integration | macOS quality bar first |

### Spreadsheet milestone (merged in #42)

Done and tested in the engine: strict number inference, Excel error spelling,
UTF-16 text tables, lossless JSON export, chosen encoding and delimiter,
conversion warnings, `table_preview`, CSV/TSV classed as spreadsheets.
Done in Studio and verified in a browser harness with native calls stubbed:
sheet picker, delimiter and encoding controls, table preview, stale-result
clearing, category-aware breadcrumbs. Not yet verified in the native app: the
Studio window opened on another macOS Space during the session, so the real
window could not be driven after the rebuild.

Known gaps, in priority order:

1. Large CSV streaming. Tables are read whole (up to 2 GiB); a streaming
   reader with progress would remove that ceiling.
2. Spreadsheet transformations beyond the table editor (`sheet-edit`, which
   does column choice and rename, find and replace, filter, sort, fill, trim,
   remove empty and repeated rows, transpose and CSV formula protection):
   reordering columns in Studio (the engine already honours the order given),
   date standardisation, splitting and joining columns, and a preview of the
   edited result rather than the original.
3. Formulas are flattened to values; preserving them in XLSX output needs the
   formula text from calamine and a writer option.
4. Settings audit of every other tool, using the spreadsheet workspace as the
   reference: visible defaults, Advanced disclosure, preview where it helps.
5. Native Studio runs of the PDF page numbers and watermark tools, which were
   only exercised through the CLI and engine.

### Website (core design frozen after PR #49)

Status by verification level:

- **Implemented:** new home, features, download and about pages with a shared
  design system, light/dark appearance toggle, mobile menu, equal-size feature
  cards with search and category filters, and `<picture>` screenshots that swap
  with the site appearance.
- **Unit-tested:** `scripts/check-website.mjs` checks links, anchors, srcsets,
  screenshot manifest and sample hashes.
- **Browser-tested with stubs:** `npm test` in `website/` runs Playwright and
  axe on all four pages at 320–2560 px in both appearances, plus the Wirl demo,
  download selection (with fixture installers), screenshot swapping and the
  mobile menu. Screenshots come from the real Studio interface with the native
  side simulated (`cd website && npm run shots`); recapture after Studio UI changes.
- **Production:** PR #49 is live at filewirl.vercel.app. Checked after deploy:
  new privacy section, 85 available tools on the home page, no checksum block on
  the download card, the macOS DMG link and the Studio screenshots return 200.
- **Known limits:** Studio screenshots are still browser-harness captures with
  simulated native calls. Replace them with captures from the installed app once
  the application redesign lands. Windows and Linux downloads are not available.
- **Rule:** from here the website changes only for screenshots, tool data
  (`scripts/sync-website-tools.py`), documentation and release information.

### Not started

Offline OCR and searchable PDF, background removal and upscaling, video-to-GIF,
thumbnails, audio removal, MP3 output, legacy DOC/PPT, barcode tools,
onboarding, signed updates, Windows and Linux applications.
## Blocked on owner credentials

The update architecture is implemented and tested ([updates](updates.md)), but
these items need things only the owner can supply. No secret is ever committed.

- **Update signing key pair.** Generate it with `minisign -G`, commit the
  public key to `apps/studio/src-tauri/updater/filewirl-update.pub` and add the
  secret key and password as the `UPDATE_SIGNING_KEY` and
  `UPDATE_SIGNING_PASSWORD` repository secrets. Until then installs fail
  closed and updates are manual downloads. Then run `release.yml` once to prove
  the workflow end to end and install the result over an older build.
- **Apple Developer ID certificate and notarization credentials**
  (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`,
  `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD`). Without them releases are
  ad-hoc signed development bundles.
- **Windows code-signing certificate and Linux packaging** for in-place updates
  there; today those systems open the verified installer. Studio needs Windows
  and Linux release jobs beside the macOS one.
- **Universal DMG in the draft release.** The release workflow publishes the
  update archive and feed; attaching the `.dmg` that first-time installs use
  still goes through the existing universal packaging scripts.
thumbnails, audio removal, MP3 output, legacy DOC/PPT, barcode tools,
onboarding, signed updates, Windows and Linux applications.
