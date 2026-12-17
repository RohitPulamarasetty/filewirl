# Competitor research and feature-gap matrix

Researched 2026-12-16 (commit `8afaca7`). Companion: [tool-inventory.md](tool-inventory.md).

Update 2026-12-17: Repair, soft subtitles and barcodes were built after this
analysis; see [deferred-tools.md](deferred-tools.md).

## How to read this

- Filewirl status was checked by reading code, not by running the tools.
- Competitor facts come from the pages listed below, as returned by an automated page reader. Pricing and limits change; nothing was tested by hand.
- **Demand** (H/M/L) is a judgement from how many of these products offer the feature. There is no usage or search-volume data behind it.
- **Feasibility** is rough effort: S, M or L. It is an estimate, not a spike result.
- **Platforms**: "all" means macOS, Windows and Linux are expected to work because the route is pure Rust or already-bundled code. No new capability has been built or tested.

Acceptance bar for a new tool: fully offline; no AI models, GPU, cloud or paid API; small size increase; maintained, permissively licensed library (`deny.toml`); macOS, Windows and Linux; not a duplicate.

## Competitors

| Product | What it offers (as read) | Where files go / platforms | Source |
| --- | --- | --- | --- |
| iLovePDF | Organise, compress, repair, OCR, Office both ways, PDF/A, edit, forms, sign, redact, compare, AI summary/translate, workflows | Web; desktop app for Windows and Mac that works offline, desktop tools are paid | [home](https://www.ilovepdf.com/), [sign](https://www.ilovepdf.com/sign-pdf), [desktop](https://www.ilovepdf.com/desktop) |
| iLoveIMG | 13 tools: compress, resize, crop, rotate, convert, photo editor, watermark, meme, blur face, upscale, remove background, HTML to image | Web | [home](https://www.iloveimg.com/) |
| Smallpdf | 48 listed: PDF conversions, OCR, edit, annotate, form filler, sign, redact, flatten, PDF/A, AI tools | Web. Free limits not verified | [tools](https://smallpdf.com/pdf-tools) |
| Adobe Acrobat online | Convert, compress, edit, merge/split, number pages, fill & sign, form filler, e-signature requests, many AI tools. Redact and compare appear to be paid Acrobat features | Web; free use is quota-limited, 100 MB | [online](https://www.adobe.com/acrobat/online.html), [FAQ](https://helpx.adobe.com/document-cloud/faq/free-online-pdf.html), [pricing](https://www.adobe.com/au/acrobat/online/pricing.html) |
| PDF24 | The broadest PDF list: sign, redact, metadata removal, page size, header/footer, overlay, bookmarks, extract images, compare, forms, flatten, repair, OCR, PDF/A, verify signatures | Web; Creator desktop is free and offline, Windows 10/11 only. Offline redact and compare not confirmed | [all tools](https://tools.pdf24.org/en/all-tools), [Creator](https://tools.pdf24.org/en/creator) |
| Sejda | Editor (text, images, signatures typed/drawn/uploaded/photographed, forms, whiteout, annotate, shapes, links), split by bookmarks/size/text, header/footer, Bates, resize, n-up, redact, flatten, repair, OCR, workflows | Web and offline desktop for macOS, Windows, Linux; free tier 3 tasks a day, 50 MB, 200 pages | [home](https://www.sejda.com/), [editor](https://www.sejda.com/pdf-editor), [desktop](https://www.sejda.com/desktop) |
| Stirling PDF | 50+ PDF tools including sign, redact, OCR, pipelines, API | Self-hosted, browser or desktop; "open-core" (licence text not read) | [repository](https://github.com/Stirling-Tools/Stirling-PDF) |
| CloudConvert | 225 formats in 11 categories, codec and quality options, API | Upload; deleted after processing | [home](https://cloudconvert.com/) |
| Convertio | 300+ formats, OCR, fonts, vector | Upload; 1 GB maximum | [home](https://convertio.co/) |
| FreeConvert | 1500+ conversions, compressors, video crop/trim, PDF tools | Upload; 1 GB, files deleted after 8 hours | [home](https://www.freeconvert.com/) |
| TinyWow | PDF, image, video, AI writing and utility tools | Upload; deleted after 1 hour | [home](https://tinywow.com/) |
| XnConvert | 80+ batch image actions, presets, watch folders, 500+ input formats | Desktop: macOS, Windows, Linux (also mobile); free for private use, paid for companies | [page](https://www.xnview.com/en/xnconvert/) |
| HandBrake | Video transcoding, presets, queue, filters, subtitles, chapters, AV1/HEVC/ProRes | Desktop: macOS, Windows, Linux; mostly GPLv2 | [features](https://handbrake.fr/features.php), [1.11 release](https://www.opensourceforu.com/2026/03/handbrake-1-11-debuts-prores-and-dnxhr-with-mov-output-support/) |

Position: Filewirl already covers more families offline (documents, sheets, data, archives, audio, video, utilities) than the PDF sites. Its clearest gap against every PDF competitor is **doing something on the page**: sign, fill, redact, add content.

## Gap matrix

Privacy is "local" for every row that could be accepted; the column notes only extra concerns.

### PDF

| Capability | Filewirl status (code) | Demand | Feasibility | Platforms | Privacy | Dependency / licence | Decision and reason |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Visual signing (drawn, typed, image; many placements; initials; date; saved signatures) | Missing; no placement code in `crates/core/src/pdf_stamp.rs` or `PdfToolsWorkspace.svelte` | H | M | all | Saved signatures are sensitive: local, opt-in, deletable | None new (`lopdf`, `image`) | **Build.** Offered by iLovePDF, Smallpdf, Adobe, PDF24, Sejda. Not a certificate signature, and the UI must say so |
| Add text or image to a page | Missing | H | S once signing exists | all | local | None new; text via `files/pdf_fonts.rs` | **Build** as part of the same tool |
| Form fill and flatten | Missing. `pdf_tools.rs` only detects `AcroForm` (`forms` flag) | H | M | all | Typed values stay local | None new; appearance streams must be written by Filewirl | **Build.** AcroForm only; refuse XFA |
| True redaction | Missing for PDF. Images only (`redact.rs`); `files/pdf_crop.rs` states cropping hides, not removes | H | M | all | A wrong implementation leaks data | None new: render with `hayro`, write with `lopdf` | **Build** by rasterising redacted pages. Selective removal of text operators is rejected as too easy to get wrong |
| Annotations (highlight, draw, shapes, notes) | Missing | M | M | all | local | None new | **Defer** until placement ships. Flattened highlight and shapes are a cheap follow-up |
| Edit existing text | Missing | M | L | all | local | No suitable library known | **Reject.** Reflow and font handling are out of scope |
| Header / footer, Bates | Partial: page numbers with `{n}`/`{total}` (`pdf_stamp.rs`) | M | S | all | local | None new | **Improve** page numbers; no new tool |
| Watermark | Partial: text only (`PdfTextWatermark`); Studio does not expose colour or margin | M | S | all | local | None new | **Improve** with image watermark, colour, margin |
| Keep bookmarks, forms, tags on merge/split/extract | Partial: kept only when one document keeps all its pages (`rearrange`); otherwise the new catalog holds only `Pages` (`build` in `pdf_tools.rs`) | H | M | all | local | None new | **Improve.** Silent loss is worse than a missing tool |
| Bookmarks: edit, split by bookmark | Missing (only `outlines` flag) | L | M | all | local | None new | **Defer** |
| Metadata removal | Exists: PDF properties > Remove (Info and XMP), `PdfMetadataEdit` | M | - | all | Does not clean attachments or image EXIF inside pages (not verified) | - | **Improve** discoverability (search alias). A new tool would duplicate |
| Page resize (A4/Letter, scale, margins) | Missing; crop only (`files/pdf_crop.rs`) | M | S | all | local | None new | **Build** |
| N-up, booklet, poster | Missing | L | M | all | local | None new | **Defer** |
| Extract embedded images | Exists: `office-media` accepts PDF (`files/pdf_media.rs`) | M | - | all | local | - | **Reject** (duplicate). Add a PDF-side alias |
| Repair | Missing as a tool; damaged files are refused | M | M to L | all | local | `lopdf` only; recovery quality unknown | **Defer.** Needs a corpus of broken files first; promising repair without it is misleading |
| Compare PDFs | Partial: `file-compare` compares bytes and text lines (`files/utilities.rs`), not page content | M | M | all | local | None new: `hayro-interpret` text plus `similar` | **Defer**, then add as a PDF mode of File compare (text diff per page) |
| Compress to a target size | Partial: four fixed levels (`pdfPages.ts`), no target | H | M | all | local | None new | **Improve** by stepping quality and edge; report when unreachable |
| Protect options | Partial: engine has `owner_password` and `edit`, Studio sends neither | L | S | all | local | None new | **Improve** (expose existing options) |
| PDF to images / images to PDF / organise / rotate / unlock | Exists (`pdf_render.rs`, `image_pdf.rs`, `pdf_tools.rs`) | H | - | all | local | - | Keep |
| OCR | Missing (`files/pdf_text.rs` says so) | H | L | all | local | Practical engines need trained recognition models | **Reject** under the no-AI-models rule. Revisit only if the owner changes it |
| PDF to Word/Excel/PowerPoint with layout | Partial: PDF to text/document model (`document-convert`, `pdf-text`); layout not reconstructed; no Excel or slides output | H | L | all | local | No suitable library known | **Reject** for now: poor fidelity would disappoint |
| PDF/A | Missing | L | L | all | local | Needs font embedding, ICC, validation (veraPDF is Java) | **Defer.** Cannot claim conformance without a validator |
| Certificate signatures and verification | Missing | L | L | all | Handles private keys | `cms` 0.2.3 stable, Apache-2.0/MIT ([crates.io](https://crates.io/crates/cms)); higher-level signing crates not vetted | **Defer.** Trust, revocation and timestamps need network or careful wording |
| HTML or URL to PDF | Partial: local HTML file converts (`files/html.rs`) | L | L | - | URL fetch is network | Browser engine | **Reject** (offline rule, size) |
| AI summary, chat, translate | Missing | M | - | - | - | Models or cloud | **Reject** |

### Images

| Capability | Filewirl status (code) | Demand | Feasibility | Platforms | Privacy | Dependency / licence | Decision and reason |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Target-size compression | Partial: JPEG and lossy WebP, KB field, minimum quality, downscale (`types.rs`, `App.svelte`) | H | S | all | local | None new | **Improve**: presets, AVIF (and HEIC where available), auto-switch from formats that cannot target |
| Smaller PNG | Partial: fast/balanced/high (`PngCompression`) | M | S | all | local | `oxipng` 10.2.1, MIT ([crates.io](https://crates.io/crates/oxipng)); `imagequant` is GPL-3 ([crates.io](https://crates.io/crates/imagequant)) and rejected; `color_quant` is already a dependency | **Defer** until the size and gain of `oxipng` are measured |
| Collage, contact sheet | Exists: Combine images grid, labels (`combine.rs`) | M | - | all | local | - | **Reject** (duplicate). Add search aliases |
| Saved presets, watch folders (XnConvert) | Partial: favourites and recent only (`toolPrefs.svelte.ts`) | M | M | all | Watch folders act unattended | None new | **Improve** later with named presets; **defer** watch folders |
| SVG optimisation | Missing; SVG is input only (`svg.rs`) | L | M | all | local | `oxvg_optimiser` 0.0.10, MIT ([crates.io](https://crates.io/crates/oxvg_optimiser)); `usvg` rewrite would alter structure | **Defer**: optimiser is pre-1.0 |
| Background removal, upscaling, face blur, restoration | Missing | H | - | - | - | AI models | **Reject** |
| Meme maker | Partial via text watermark | L | - | - | - | - | **Reject** |

### Audio and video

| Capability | Filewirl status (code) | Demand | Feasibility | Platforms | Privacy | Dependency / licence | Decision and reason |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Loudness normalisation | Partial: peak to -1 dB (`files/media.rs`) | M | S | all | local | `ebur128` 0.1.11, MIT ([crates.io](https://crates.io/crates/ebur128)), measured in Filewirl's own pipeline | **Improve** |
| Speed change | Partial: audio (keeps pitch, needs engine) and GIF; no video | M | S to M | all with engine | local | Bundled engine | **Improve**: add to Convert video |
| Replace or add audio track | Missing; only remove (`files/video_mute.rs`) | M | M | all with engine | local | Bundled engine; codec limits in `docs/media-compatibility.md` | **Build** |
| Thumbnails | Exists: Video to pictures (`files/video.rs`) | M | - | needs engine | local | - | **Reject** (duplicate) |
| Media metadata removal | Partial: engine video conversion drops it (`-map_metadata -1`, `files/video.rs`); audio conversion maps source tags (`files/media.rs`); tags can be cleared one file at a time (`audio-tags`). Other routes not verified | M | S to M | all | Location in phone video is a real leak | Bundled engine, stream copy | **Build**: one batch tool for audio and video, verified by re-reading the output |
| Subtitles (extract, embed, burn in) | Missing (`-sn` drops them) | M | M (soft), L (burn) | engine-dependent | local | Burn-in needs a text renderer in the engine; engine build and licence not checked | **Defer** |
| Video compress to target size | Partial: custom bitrate | M | M | engine-dependent | local | Bundled engine | **Improve** later: derive bitrate from size and duration |
| GPU encode, DVD input, queue (HandBrake) | Missing | L | L | - | - | GPL components | **Reject** |

### Files and utilities

| Capability | Filewirl status (code) | Demand | Feasibility | Platforms | Privacy | Dependency / licence | Decision and reason |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Barcodes (Code 128, EAN, UPC) | Missing; QR only (`files/qr.rs`) | M | S to M | all | local | `rxing` 0.9.4, Apache-2.0 ([crates.io](https://crates.io/crates/rxing)) reads and writes; `barcoders` 2.0.0 MIT/Apache-2.0 writes only, last release April 2024 ([crates.io](https://crates.io/crates/barcoders)) | **Defer** until `rxing` size and dependency tree are measured; then improve the QR tools |
| File encryption | Exists: AES-256 ZIP and 7Z (`files/archive.rs`) | M | - | all | local | - | **Reject** (duplicate). Add "encrypt" search alias |
| Folder size analysis | Partial: `file-report` accepts folders and lists file sizes, no totals per folder | L | S | all | Report contains file names | None new | **Improve**: folder totals and largest files in File information |
| Batch organise (move into folders by date/type) | Partial: `batch-rename` renames or copies only | L | M | all | Moves originals unless copying | None new | **Defer**: needs undo and collision design |

## Prioritised build list

Order weighs user value, risk of data loss or leaks, and reuse. All outputs keep the existing rules: new file, validated, never overwriting.

1. **Keep bookmarks, forms and tags in merge, split and extract** (improve). Settings: keep bookmarks (on); merge adds one bookmark per source file (on/off); rename clashing form fields automatically. Until done, warn when something will be dropped.
2. **Sign and add to PDF** (new). Signature from drawing, typed name (choice of installed fonts) or PNG/JPEG; ink colour; remove white background for images; initials; date (format choice, today or typed); free text (font, size, colour); image. Placement: drag, resize, duplicate, delete, per page; apply to this page, all, or a range. Saved signatures and initials: opt-in, listed, deletable, local only. Warn that an existing certificate signature will be invalidated, and that this is not a certificate signature.
3. **Fill PDF form** (new). Text, multiline, checkbox, radio, dropdown, list fields; keep fillable or flatten; flatten-only action; clear values; non-Latin text through installed fonts; refuse XFA; password support.
4. **Redact PDF** (new). Draw areas per page, repeat area on a page range, search text and mark matches; black or white fill; resolution 150/200/300 ppi; redacted pages become pictures; always remove metadata, XMP, attachments, annotations, bookmark titles and structure tree; verify by extracting text from the output; show the result before the user relies on it and state that redacted pages lose selectable text.
5. **Watermark, header and footer** (improve). Image watermark (width %, opacity, position, rotation); text colour and margin; tiled option; header/footer with left/centre/right text, `{n}` `{total}` `{date}` `{file}`, Bates prefix, digits and start; page range.
6. **Resize PDF pages** (new). A4, A3, A5, Letter, Legal, custom mm; orientation auto/portrait/landscape; fit or keep scale; margin; alignment; page range.
7. **Compression targets** (improve). PDF: target KB/MB, minimum quality, report if unreachable. Images: 100 KB, 200 KB, 500 KB, 1 MB, custom; AVIF target; minimum quality; allow downscale.
8. **Remove media metadata** (new, batch). All tags, or keep title/artist; keep cover art (off); no re-encoding; report which fields were found and removed; refuse containers that cannot be verified.
9. **Loudness normalisation** (improve). Off / peak / loudness; target -14, -16, -23 LUFS or custom; true-peak ceiling -1 dB; report measured values.
10. **Video speed** (improve). 0.5, 0.75, 1.25, 1.5, 2x; keep audio pitch or mute.
11. **Replace or add audio** (new). One video plus one audio file; replace or mix; volume for each; offset; loop or trim to video length; copy the picture without re-encoding where the container allows.
12. **Small exposures and aliases** (improve). Protect PDF: owner password, allow editing. Search aliases: collage, contact sheet, encrypt, remove PDF metadata, extract images from PDF. File information: folder totals and largest files.

Items 2 to 4 share one page canvas and one "draw onto pages" engine step; build that first as part of item 2. Items 1 to 8 need no new dependency. Item 9 adds `ebur128`; confirm licence and size with `cargo deny` before merging.

## Not verified

- Smallpdf free-tier limits and any offline app.
- Whether PDF24 Creator redacts or compares offline.
- Any current HandBrake behaviour beyond its features page and release coverage.
- Stirling PDF's exact licence.
- Size impact of `oxipng`, `rxing`, `ebur128`.
- Whether the bundled media engine can stream-copy every container needed for items 8 and 11.
- How `hayro` renders annotations and form appearances; test before shipping items 3 and 4.
