# What Filewirl can do today

The detailed support list and its verified limits. The [README](../README.md) has the short version; the [capability matrix](capability-matrix.md) tracks platform status.


- Static JPEG, PNG, WebP, single-page 8-bit TIFF, sRGB BMP, ICO and single-frame GIF conversion. Still AVIF, JPEG XL and JPEG 2000 images open in every image tool and save as any of those formats. Images can also be saved as still AVIF with a quality setting; AVIF output is tagged sRGB, so profiled inputs need explicit sRGB conversion, and EXIF is not retained in AVIF output. Lossless 8-bit JPEG XL output works the same way, and every JPEG XL export is checked sample for sample before it is saved. HEIC and HEIF photos open the same way on macOS, using the system's own codec, and images can be saved as HEIC there with a quality setting (sRGB, without EXIF). Windows/Linux HEIC support and camera RAW are not available yet. GIF uses up to 256 colours; choose binary transparency, an alpha cutoff or a matte background. Animated GIFs are rejected by static operations. The separate Animation frames workspace inspects timing and extracts an explicitly selected composited frame as PNG, or all frames and a timing manifest into a new folder. ICO imports use the largest representation; icon exports can contain multiple square sizes up to 256 pixels. Lossless formats retain decoded samples; profiled BMP, ICO and GIF exports require explicit sRGB conversion.
- WebP lossless output by default, or explicit lossy compression with quality 1–100 and lossless alpha (up to 16,383 pixels on each side, the WebP limit).
- JPEG and explicitly lossy WebP target-byte compression, with minimum/maximum quality and optional downscaling. Encoded metadata counts towards the limit. Lossless PNG encoding with Fast, Balanced and High effort controls, including edit previews and measured sizes.
- Self-contained static SVG input to raster images in current source builds. External resources, embedded images, scripts and animation are rejected. Rendering uses natural dimensions and the bundled font; outline text for exact lettering. This is newer than the downloadable preview.
- Combine mixed supported static images into a PDF, or create individual PDFs in one safely published folder. Arrange pages, rotate inputs, choose paper size/orientation/margins/fit, make grids and add page numbers. Lossless sRGB image storage is the default; JPEG compression is explicit. Current source builds only, newer than the downloadable preview.
- PDF tools: merge PDFs, organise pages with real page thumbnails (drag to reorder, multi-select, repeat, rotate, delete, undo/redo), extract pages, split by every page, groups or ranges, edit or remove document details, compress with picture quality levels or losslessly (with a before/after size comparison), add AES-256 password protection, unlock PDFs you have the password for, save pages as PNG or JPEG images at 72–300 ppi, add page numbers (formats such as “Page 3 of 12”, nine positions, any start number, optional unnumbered cover) and stamp text watermarks across all or chosen pages with size, opacity and a diagonal option. Page numbers and watermarks are real, selectable text using installed system fonts. Everything runs offline; originals and existing files are never replaced. Current source builds only.
- Pixel cropping with a visual preview and aspect presets, percentage or pixel resizing, explicit exact dimensions, rotation, flips and orientation normalization.
- Blur and redact: draw areas over faces, number plates or text in each image and pixelate, blur or black them out. Hidden pixels are replaced in the saved copy, not covered by a layer, and embedded EXIF thumbnails are never copied. Current source builds only.
- Inspect EXIF/GPS details and explicitly retain authorship, camera, capture-date or GPS groups in JPEG, PNG, WebP and TIFF copies. EXIF/XMP removal remains the default; colour profiles are handled separately.
- Image thumbnails, colour-managed previews up to 2048 pixels, zoom and keyboard panning, plus comparisons with saved copies or trial edits. Preview edits and encoded sizes before exporting; temporary trial files are removed before the preview returns.
- Extract dominant sRGB colour palettes from originals or saved copies, accounting for transparency without writing image files.
- Export beside originals or into a chosen folder, with filename templates and ordered batch numbering. Existing files are never replaced.
- Canvas sizing with anchor positions and transparent or coloured backgrounds, plus pixel borders.
- Text and selected-image watermarks with nine positions, size, opacity and margins. Text supports multiline shaping and colour; the included OFL font has bounded character coverage. Image overlays retain proportions and transparency.
- Grayscale, exposure, contrast and saturation, plus a chosen JPEG background. Supported RGB colour profiles are retained.
- Safe output naming, original-file preservation, cancellation and per-file batch results.
- Image inspection and streaming SHA-256 checksums.
- Documents and slides: Word (DOCX/DOCM), OpenDocument, RTF, Markdown, HTML, text, EPUB and PowerPoint (PPTX) or OpenDocument slides convert to PDF, DOCX, ODT, HTML, Markdown, RTF or text, with headings, lists, tables, links and speaker notes. Documents, slides and sheets merge into one file, and pictures and media inside Office files and PDFs can be saved (JPEG and JPEG 2000 pictures in PDFs are copied unchanged; others become PNG with their transparency; fax, JBIG2 and special colour spaces are skipped with a notice). PDFs written by Filewirl embed subsets of installed system fonts, so Greek, Cyrillic, CJK, Hangul, Devanagari, Arabic and Hebrew (right to left) and symbols appear correctly; only characters no installed font can draw become “?”, and a notice says how many. Converted documents use Filewirl’s clean layout, not the original page design. Legacy .doc and .ppt are not supported.
- Spreadsheets and data: Excel (XLSX, XLSM, XLSB, XLS), OpenDocument sheets, CSV and TSV convert to XLSX, CSV, JSON, HTML, Markdown, PDF and more, and merge into one workbook. CSV files merge by header, split into parts and get cleaned of blank and duplicate rows. JSON, JSON Lines, YAML, TOML and XML convert between each other and pretty-print or minify with validation; text encodings convert to UTF-8; Base64 encodes and decodes. QR codes are made from typed text or links, or one per line of a text or CSV list, as PNG or SVG with a chosen error-correction level (Wi-Fi codes are named by network, never by password), and read from photos and screenshots into TXT, CSV or JSON.
- Archives: create ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2 and TAR.XZ; extract those plus single GZ, BZ2 and XZ files into a new folder with path-traversal and size protections; repack between formats. ZIP and 7Z can be protected with AES-256, and protected ZIP and 7Z archives open with their password, which is never stored. RAR is not supported. ZIP, 7Z and TAR contents can be browsed and extracted selectively (up to 5,000 entries are listed, fewer when names are long), and any readable archive can be checked for damage; plain TAR has no content checksums.
- Audio and video: audio reads MP3, M4A, AAC, WAV, FLAC, OGG Vorbis, AIFF and CAF, and the soundtrack of MP4, MOV, M4V, MKV and WebM. It saves WAV and FLAC everywhere and M4A (AAC), Apple Lossless, AIFF and CAF with the encoders built into macOS, with trimming, volume, normalising, fades, resampling and joining. Studio previews a chosen audio or video file and the saved result, with a keyboard-operable trim bar, a frame picker for thumbnails, a waveform for soundtracks up to 20 minutes and the measured size change; files are streamed to the window by id from this computer only, and a format the window can’t play is shown as still frames made by the media engine (no sound in that case). Quality is Smaller file, Balanced, High quality or Custom bitrate, with resolution and frame rate under Advanced; the codec follows the format. With the media engine, soundtracks the built-in decoder lacks, such as Opus in WebM or MKV, are decoded by the engine, encoding shows a percentage for every video format with a known length, and Wirl offers MP4, GIF, WebM and thumbnail actions for MP4, MOV, M4V, 3GP, MKV, WebM and AVI. With the media engine, video converts to MP4, MOV, M4V, WebM, MKV or GIF with resize, crop, rotate, flip, trim, frame rate and bitrate, and saves thumbnails or frames; opening a video shows its duration, size, codecs, frame rate and bitrate; MP3 and Opus audio output become available. Without it, macOS converts MP4, MOV and M4V with Apple presets. Release builds do not include the engine yet. Audio can also be split into equal parts, sped up or slowed down, have silences shortened and its tags edited; video can be split, joined and reshaped to another aspect ratio; animated GIFs can be resized and retimed. Splitting and joining video, speed and tags need the media engine.
- File utilities: SHA-256/SHA-512/SHA-1/MD5 checksum lists and verification against SHA256SUMS-style lists, duplicate and similar-picture reports (nothing is deleted), file comparison with text differences, batch renaming with a preview (to copies by default, or in place with rollback), file reports that flag wrong extensions, and splitting and rejoining large files.

```sh
cargo run -p filewirl-cli -- convert photo.jpg --to webp
cargo run -p filewirl-cli -- convert photo.jpg --to jpeg --target-bytes 100000 --allow-downscale
cargo run -p filewirl-cli -- convert photo.png --to webp --webp-lossy --target-bytes 100000 --allow-downscale
cargo run -p filewirl-cli -- convert photo.png --to webp --crop 40,20,640,480
cargo run -p filewirl-cli -- convert photo.jpg --to jpeg --redact 120,80,200,160 --redact-style blur
cargo run -p filewirl-cli -- convert photo.png --to webp --resize-percent 50
cargo run -p filewirl-cli -- images-to-pdf photo.jpg diagram.png --options '{"paper":{"kind":"a4"},"margin_mm":10}'
cargo run -p filewirl-cli -- pdf merge report.pdf appendix.pdf
cargo run -p filewirl-cli -- pdf pages report.pdf --pages "3,1-2@90" --remove-metadata
cargo run -p filewirl-cli -- pdf split report.pdf --ranges 1-3,4-9
cargo run -p filewirl-cli -- pdf compress scan.pdf --pictures balanced
cargo run -p filewirl-cli -- pdf protect report.pdf --new-password "correct horse" --no-copy
cargo run -p filewirl-cli -- pdf unlock report-protected.pdf --password "correct horse"
cargo run -p filewirl-cli -- inspect photo.jpg
cargo run -p filewirl-cli -- checksum download.zip
cargo run -p filewirl-cli -- tool --list
cargo run -p filewirl-cli -- tool document-convert notes.docx --to pdf
cargo run -p filewirl-cli -- tool data-convert config.yaml --to json --options '{"pretty":true}'
cargo run -p filewirl-cli -- tool archive-create report.pdf data.csv --to 7z
cargo run -p filewirl-cli -- tool duplicates ~/Pictures/Trip
```

Use the toolchain in `rust-toolchain.toml`. See [contributing](../CONTRIBUTING.md) for builds/tests and the [processing architecture](architecture.md) for format, colour, resource and cancellation limits.

The macOS Wirl and Studio image workspace connect to the same verified tools. Studio offers a discovery-first Home, a ⌘K / Ctrl K search palette that understands everyday requests offline (such as “heic to jpg”, “under 100 KB” or “delete pages 2 to 5”), an All tools catalogue, favourites and recent tools, image and PDF categories, compact navigation and appearance settings. The workspace has remembered panel widths, keyboard resizing, file selection/removal/order, continuous preview zoom, drag panning, linked side-by-side views and a before/after slider for matching dimensions. Back and Forward restore tool settings during the session. A generated core tool registry keeps discovery aligned with implemented routes. Native Wirl offers experimental Hold Shift and Automatic drag modes; see the [platform integration limits](wirl-platforms.md). Studio compares original and saved images side by side, with measured file sizes. It also calculates SHA-256 checksums for regular files, with batch results and comparison against an expected hash. These are development builds available from source. Additional processing tools remain planned; see the [implementation roadmap](roadmap.md). The website’s feature catalogue distinguishes working source features, development work and planned tools.


## Website


The [Filewirl website](https://filewirl.vercel.app/) and [website source](../website/) include a searchable feature catalogue, light/dark/system appearance, platform release selection and an interactive Wirl demonstration. Prepared photo outputs come from the verified image engine; visitors’ files are never opened or uploaded.

```sh
python3 -m http.server 4173 --directory website
```

Open `http://localhost:4173`. No package installation or backend is needed.

For a temporary Vercel preview, import this repository and select **Root Directory: `website`**, **Framework Preset: Other**, **Output Directory: `.output`**, with an empty install command. The checked-in build command prepares a static output with canonical metadata; Vercel previews receive `noindex` directives. The checked-in `website/vercel.json` supplies the static settings. `website/site-config.json` is the production-domain source; run `node website/scripts/prepare-site.mjs` after changing it. Preview deployments show the selected Git branch; local changes must be pushed to that branch before Vercel can see them.

