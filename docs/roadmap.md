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
