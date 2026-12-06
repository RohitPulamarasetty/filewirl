# Feature gaps against common file utilities

This audit compares Filewirl with the practical feature sets of iLoveIMG,
iLovePDF, CloudConvert and similar utilities (Smallpdf, Convertio, Squoosh,
FreeConvert). It is a prioritised work list, not a promise. Competitor coverage
is stated from their public tool lists; Filewirl status is taken from the tool
registry (`crates/core/src/tools.rs`) and [capability-matrix.md](capability-matrix.md),
which stays the record of verification level.

Filewirl's constraints decide the "Offline" column: processing must run on the
user's machine, with no upload, and any optional model must be downloaded once
on request, verified against a pinned SHA-256 and then used offline. Licences
must be compatible with the repository's MIT/Apache distribution and listed in
`THIRD_PARTY_NOTICES.md`; GPL/AGPL/LGPL or "non-commercial" code and weights are
rejected rather than linked.

Effort: **S** under a day, **M** a few days, **L** a week or more, **XL**
needs a model/engine integration project. Status values: **Done**, **Partial**,
**Missing**. "Shipped by this work" names rows implemented alongside this
document; the capability matrix states how each was verified.

## Priority matrix

| # | Tool | Competitors | Filewirl status | Effort | Dependency and licence | Offline feasibility |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | PDF text extraction (TXT, Markdown, JSON by page) | iLovePDF (PDF to text via OCR), Smallpdf, CloudConvert | **Shipped by this work** (`pdf-text`). Was Missing; Convert documents could only save a PDF's text inside a document | S | `lopdf` text decoding already in the tree (MIT); no new crate | Full. Text-layer PDFs only; scans need OCR (row 9) |
| 2 | Crop PDF (margins, per page range) | iLovePDF Crop PDF, Smallpdf | **Shipped by this work** (`pdf-crop`) | S | `lopdf` (MIT), existing | Full. Sets CropBox, content stays recoverable: documented, not a redaction |
| 3 | Remove audio from video (mute) | CloudConvert, Clideo, FreeConvert | **Shipped by this work** (`video-mute`) | M | None. Pure-Rust MP4/MOV box rewrite, no re-encode, so every platform | Full. MP4, MOV, M4V, 3GP; MKV/WebM later |
| 4 | Video frame / thumbnail | CloudConvert, Convertio, Clideo | Missing. See Video below for the platform decoder decision | M | macOS AVFoundation via `objc2` (MIT); Windows Media Foundation; Linux GStreamer. No bundled H.264 decoder | Full where the OS decodes the codec; reports it otherwise |
| 5 | Video to GIF | CloudConvert, Ezgif, Convertio | Missing | M | Frames from row 4 plus `gif` (MIT/Apache, already used) and the in-tree palette code. `gifski` is AGPL and rejected | Full, same platform limits as row 4 |
| 6 | Barcode read/write beyond QR (Code 128, EAN, Data Matrix, PDF417) | Barcode generators, ZXing web | Partial: QR create/read (`qr-create`, `qr-read`) only | M | Read: `rxing` 0.9 (Apache-2.0, ~0.9 MB crate, pure Rust ZXing port). Write 1D: `barcoders` 2.0 (MIT/Apache-2.0) or `rxing` writers | Full |
| 7 | OCR: image to text, searchable PDF | iLovePDF OCR, Smallpdf, CloudConvert | Missing | XL | `ocrs` 0.14 + `rten` 0.28 (MIT/Apache-2.0, pure Rust, no system library); models `text-detection.rten` and `text-recognition.rten` (~10 MB, MIT/Apache upstream). Alternative: Tesseract (Apache-2.0, C++ build, per-language `traineddata` 4–15 MB) | Full after a one-time, user-confirmed model download, checksummed, kept in the app data directory. Latin script first |
| 8 | Remove background | iLoveIMG, remove.bg, Canva | Missing | XL | `tract-onnx` 0.23 (MIT/Apache-2.0, pure Rust) or `ort` (MIT/Apache-2.0, ships a native ONNX Runtime library, tens of MB). Model: U²-Net-P (Apache-2.0, ~4.7 MB) or IS-Net general (Apache-2.0, ~170 MB). RMBG-1.4 is non-commercial and rejected | Full after optional model download. Quality is below paid services; state it |
| 9 | Upscale / enhance resolution | iLoveIMG Upscale, Upscayl, Let's Enhance | Partial: Lanczos resize and Enhance (sharpen, denoise, auto levels). No learned super-resolution | XL | Real-ESRGAN `realesr-general-x4v3` (BSD-3-Clause, ~5 MB) via `tract-onnx`; same runtime as row 8 | Full after optional model download. CPU time is high on large images, so tile and cap size |
| 10 | Legacy `.doc` / `.ppt` / `.xls` | CloudConvert, Zamzar, Smallpdf | Partial: `.xls` reads through `calamine`. `.doc`/`.ppt` Missing; search tells users to save as DOCX/PPTX | L | `cfb` 0.17 (MIT) plus our own Word 97 piece-table and PowerPoint record readers: text only. Full-fidelity conversion needs LibreOffice (MPL-2.0, 300 MB+), only as an optional external adapter, never bundled | Text extraction full. Layout-faithful conversion would depend on an installed LibreOffice |
| 11 | Audio: silence removal, speed/tempo, waveform, tag editing | Audacity-like web tools, CloudConvert | Partial: convert, trim, join, gain, normalise, fades, channels, sample rate. Missing the rest | M | `symphonia` (MPL-2.0 file-level, already used). Tag writing needs `lofty` (MIT/Apache-2.0) | Full |
| 12 | Video convert / compress / trim | CloudConvert, Clideo, HandBrake | Partial: macOS only through `avconvert` presets. No Windows or Linux route | XL | OS encoders (Media Foundation, GStreamer) or an optional FFmpeg the user installs. Bundling FFmpeg with x264/x265 is GPL; an LGPL-only build lacks H.264 encode. `openh264` (BSD-2-Clause) encodes Baseline H.264 but only licenses patents for Cisco's own binary; building it ourselves forfeits that | Full where an OS encoder exists |
| 13 | RAR extract | Zamzar, CloudConvert | Missing, deliberately refused | — | `unrar` bindings link UnRAR source whose licence forbids building a competing RAR compressor. Not compatible | Not offered; ZIP/7Z/TAR/GZ/BZ2/XZ cover the rest |
| 14 | Camera RAW | CloudConvert, Convertio | Missing | L | `rawler`/`rawloader` are LGPL-2.1: rejected for static linking. macOS ImageIO decodes RAW (platform route like HEIC) | macOS full; others need a permissive decoder |
| 15 | HTML to image / PDF | iLoveIMG, iLovePDF HTML to PDF | Missing | L | Needs a browser engine: not bundled. Studio's webview could print locally; unverified | Partial, deferred |
| 16 | PDF: OCR, repair, redact (content removing), PDF/A, compare, sign, fill forms, PDF to Word/Excel/PPT, flatten, grayscale | iLovePDF, Smallpdf | Missing (page numbers, watermark, protect/unlock, compress, split, merge, organise, rotate, properties and PDF to images already Done) | M to XL each | `lopdf`; PDF/A and redaction need semantics verification, signing needs `rsa`/`x509` crates (MIT/Apache-2.0) and a key-handling design | Full |
| 17 | Meme maker, photo editor canvas, collage templates | iLoveIMG | Partial: watermark text, canvas, combine, split. No template editor | L | None required; UI work | Full |
| 18 | Batch folders, watch folders, saved recipes | CloudConvert API, Zapier | Partial: every Studio tool takes many files; macOS Wirl runs actions on drop. No saved multi-step recipes or watch folder | L | None; needs design for no-clobber output planning | Full |
| 19 | Animated image editing (resize/compress GIF, WebP, APNG) | iLoveIMG, Ezgif | Partial: GIF frame extraction only | M | `gif` (already), `libwebp-sys` anim encoder (BSD-3-Clause, already linked) | Full |

## Per-area notes

### Images
Convert, compress (including target size), resize, crop, rotate, adjust,
enhance, watermark, canvas, metadata, redact, palette, icons, combine, split,
images to PDF and SVG rasterising are done, plus AVIF, JPEG XL, JPEG 2000 and
HEIC decoding. The gaps are learned: background removal and upscaling (rows 8
and 9), plus RAW (row 14). They need a model runtime, so they share one
design: a `models` directory in the app data folder, one JSON manifest pinning
each model's URL, size and SHA-256, a download button that states the size
first, and no network use otherwise. `tract-onnx` is preferred over `ort`
because it is pure Rust (no 30 MB+ native library per platform) and still
handles the small U²-Net and Real-ESRGAN graphs; speed is the cost and should
be measured before committing.

### PDF
Done: merge, split, extract, rotate, organise, compress, properties,
protect/unlock, page numbers, watermark, PDF to images, extract embedded
pictures. Shipped by this work: text extraction and crop. Still missing:
OCR, true redaction, repair, PDF/A, signing, forms, and conversion to
spreadsheets or slides. None of these may be faked: redaction that only draws a
box, or a PDF/A flag without validation, is not offered.

### OCR
`ocrs` is the only mature pure-Rust OCR engine under a compatible licence. It
supports Latin text well and has no layout analysis for tables. Tesseract has
more languages and better layout but needs a C++ build in CI for every
platform. Recommended order: `ocrs` first behind the model-download flow,
output as TXT and as a searchable PDF with an invisible text layer written by
the existing `pdf_writer`, validated by re-extracting the text (row 1 supplies
the checker).

### Video
Filewirl has no software H.264/HEVC decoder or encoder and should not bundle
one: x264/x265 are GPL, FFmpeg's useful builds are GPL or LGPL with patent
exposure, and openh264's patent grant covers only Cisco's binary. Therefore:

* Container-level work is pure Rust and cross-platform: remove audio (row 3,
  shipped), later trim at keyframes, extract the soundtrack (done).
* Anything that decodes pictures (thumbnail, GIF, compress) uses the operating
  system's decoder, as HEIC already does, and says so when the platform or the
  codec is unsupported.

### Audio
Pure-Rust decode and the existing streaming renderer cover conversion and
editing. Tag editing (row 11) is the main practical gap; MP3 encoding is still
absent for licence reasons stated in the matrix (M4A/AAC is offered instead).

### Documents, presentations, archives, data
Modern Office, ODF, RTF, Markdown, HTML and EPUB are handled; legacy `.doc` and
`.ppt` are the gap (row 10), as is layout fidelity for PPTX. Archives cover ZIP,
7Z, TAR family and single-file GZ/BZ2/XZ with AES; RAR stays refused (row 13).
Data conversion (CSV, TSV, JSON, JSONL, YAML, TOML, XML), encoding repair and
Base64 are done and need no new work.

### Barcodes
QR is done. `rxing` adds reading and writing for Code 128/39, EAN/UPC, ITF,
Data Matrix, Aztec and PDF417 in one Apache-2.0 crate; its compile time and
about 0.9 MB of source mean it should be measured before it is added.

### Batch processing
Every Studio tool accepts many files and publishes without clobbering. Missing:
saved multi-step recipes and watch folders (row 18). They sit above the engine
and should reuse its `file_tool` protocol.

## Order of work

1. Done with this audit: rows 1, 2 and 3, because they need no new dependency,
   run on every platform and can be verified with real files.
2. Next: video thumbnail and GIF through platform decoders (rows 4, 5), then
   `rxing` barcodes (row 6).
3. Then the shared model-download design, with OCR first (row 7), background
   removal (row 8) and upscaling (row 9) on top of it.
4. Legacy `.doc`/`.ppt` text extraction (row 10) and audio tag editing (row 11).

Update this file and the capability matrix together when a row changes.
