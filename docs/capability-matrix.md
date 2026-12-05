# Capability and acceptance matrix

This is the implementation inventory, not a promise of release availability.
“Core tested” means repository tests cover the implemented route and its stated
limits; it does not mean every requested edge case or platform has passed.
macOS is a developer preview. Windows/Linux GUI, installers, signing and
notarization remain unverified. Format combinations inherit every input's
admission rules; extensions alone do not establish a capability.

| Family / input formats | Operation | Implementation | Processing evidence / limits | Native acceptance |
| --- | --- | --- | --- | --- |
| JPEG/JPG, PNG, WebP, TIFF, BMP, ICO, GIF | Convert, batch export | Implemented | Core format tests; static 8-bit RGB/gray only, TIFF single page, ICO largest representation, GIF one full-canvas frame | macOS worker suite; Windows/Linux GUI open |
| Same static inputs | Lossless compression | Implemented for PNG/WebP | PNG effort and lossless WebP tests; no guaranteed reduction; GIF palette conversion changes colours | macOS worker suite |
| Same static inputs | Lossy quality and target size | Implemented for JPEG/lossy WebP | Actual complete encoded bytes, bounded quality/downscale search; WebP alpha retained | macOS worker suite |
| Same static inputs | Resize dimensions/percentage/aspect | Implemented | Core geometry, colour and bounded-resampling tests; unsupported profiles rejected | macOS worker suite |
| Same static inputs | Crop, rotate, flip | Implemented | Oriented pixel bounds; originals preserved | macOS worker suite; physical overlay interaction open |
| Same static inputs | Metadata view/remove/selected retention | Implemented with limits | Bounded EXIF allowlist; ICC separate; no EXIF retention in BMP/ICO/GIF | macOS worker suite |
| Same static inputs | DPI adjustment | Missing | No route | None |
| Same static inputs | Transparency, colour profiles, orientation | Implemented with limits | Core colour/alpha tests; non-RGB/HDR/LUT unsupported; GIF binary alpha policy | Independent native fixture decoding |
| Same static inputs | Text/image watermark, canvas, borders | Implemented | Core linear-light compositing and profile tests; bundled font coverage bounded | macOS worker suite |
| Same static inputs | Preview and before/after | Implemented | Bounded 2048px sRGB preview; trial encoding measures actual bytes | Native IPC suite and browser contracts |
| Same static inputs (2 or more) | Combine into a row, column, grid or labelled contact sheet | Implemented with limits | 10 core tests: shared preview/writer geometry, automatic or custom size, original sizes, alignment, fit or trim, rows/columns, spacing, padding, colour or transparent background, label size/colour, PNG/JPEG/WebP, no-clobber naming, originals unchanged. Inputs decode one at a time; the canvas is capped at 40 megapixels and 16,384 px per side, and automatic sizes shrink to fit instead of refusing large selections (structural ceiling 10,000 images, 4 MiB worker request). Animated inputs and colour profiles that cannot be converted safely are refused. Labels use the bundled Filewirl Sans; the Studio preview uses the same font and geometry with scaled proxies | Studio contract suite (Chromium; 1280/900/390 px, both themes, axe). Wirl “Combine” action for 2+ images (row, PNG) passes Swift availability checks |
| Same static input | Split image into tiles | Implemented with limits | 5 core tests: even grids spread remainders by at most one pixel, fixed tile sizes keep smaller edge tiles, impossible splits refused, exact PNG tile pixels, JPEG flattening onto a chosen colour, cancellation leaves no folder, a repeat split never reuses a folder. Every tile is decoded back and checked before the folder is published exclusively; at most 10,000 tiles and 512 MiB of tiles. Animated inputs and colour profiles that cannot be converted safely are refused | Studio contract suite (Chromium; 1280/900/390 px, both themes, axe) with engine-generated plans. No Wirl action yet |
| JPEG/PNG/WebP/TIFF/BMP/ICO/static GIF/SVG | One PDF, separate PDFs, mixed-image PDF | Implemented with limits | Lossless RGB/alpha or explicit JPEG; oriented sRGB pixels; grid/order/layout; staged validation and atomic no-clobber publication | Independent PDFKit rendering passed; macOS native creation/drop-channel, cancel and close cleanup passed; physical page drag acceptance open |
| Self-contained static SVG | Offline rasterization and existing image edits | Implemented with limits | Core XML/resource/expansion/alpha/format tests; natural-size raster, bundled font, no linked/embedded images | Native SVG suite; physical chooser/drop acceptance open |
| AVIF (still images) | Decode, then every static image operation | Implemented with limits | Pure-Rust `avif-decode`/`rav1d` decoder in the shared decode path, so convert, compress, resize, crop, adjust, watermark, redact, combine, split and images-to-PDF accept it. Sizes are admitted from `ispe` and the AV1 sequence header before any pixel allocation. Alpha kept, including Apple's HEVC-labelled alpha plane. `irot`/`imir` applied. Colour: embedded ICC kept; nclx sRGB/BT.709 and Display P3 converted; PQ/HLG HDR and other primaries refused. 10/12-bit samples are reduced to 8 bits. EXIF read for inspection, location removal and selected retention; XMP not read. Image sequences (`avis`) refused rather than reduced to their cover frame. Encoding: see the AVIF output row. AV1 pixel decoding runs only in the worker process, because the decoder's C-ABI entry aborts on some damaged files; Studio previews go through the worker too | 9 engine tests on macOS ImageIO-encoded fixtures (pixels within 16 levels, exact alpha, GPS removal, other operations, truncation and corruption); CLI test of 127 damaged or truncated files leaves no partial output. Studio/Wirl on-screen acceptance open |
| JPEG XL (still images) | Decode, then every static image operation | Implemented with limits | Pure-Rust `jxl-oxide` with an allocation cap. Embedded ICC kept for RGB; otherwise rendered to sRGB. HDR, CMYK and animation refused. EXIF box read; Brotli-compressed (`brob`) EXIF refused for inspection and retention, since it cannot be read yet. Encoding: not available | Engine tests with the 42-byte jxl-oxide sample codestream only. No alpha, ICC or EXIF JPEG XL fixture yet, because no encoder is installed |
| JPEG 2000 (JP2, J2K) | Decode, then every static image operation | Implemented with limits | Pure-Rust `hayro-jpeg2000`. Gray/RGB with alpha; embedded ICC kept; CMYK and other colour spaces refused. A codestream without its end marker is refused, since progressive decoding would otherwise yield a blurred image from a truncated file. EXIF read from `JpgTiffExif->JP2` UUID boxes; XMP not read. Encoding: not available | Engine tests on macOS ImageIO-encoded fixtures (alpha, ICC, colour within 3 levels, EXIF GPS removal) |
| HEIC/HEIF (still images) | Decode, then every static image operation | Implemented on macOS with limits | Headers (size, `irot`/`imir`, ICC or nclx colour, alpha, EXIF) are read by Filewirl's own parser; pixels come from the operating system's codec (macOS ImageIO), decoded only in the worker process. No HEVC decoder is bundled, which avoids redistributing patent-encumbered code. Alpha (both URNs) kept; P3/ICC passed to the shared colour pipeline; PQ/HLG refused; 10-bit reduced to 8-bit. Image sequences refused. Files whose items extend past their end are refused, because the system codec fills missing data with blank pixels. Windows (WIC with HEIF/HEVC extensions) and Linux (system libheif) report the codec as unavailable until those backends are built and verified. Encoding: not available | Engine tests compare decoded pixels with Apple's own rendering (≤ 1 level, including rotation); GPS removal; split; truncation and corruption; CLI worker test on damaged files |
| Camera RAW | Decode/convert | Missing | Planned through the same platform-codec interface | None |
| ICO | Multiple-resolution generation | Implemented | Core directory/payload/size/colour tests, 1–256px sizes | macOS worker suite; Windows shell acceptance open |
| GIF animation | Inspect, extract one/all composited frames | Implemented | Timing/disposal/interlace tests; 200 frames, 12M canvas pixels, bounded aggregate work/output | Native worker plus independent Pillow/Chromium checks |
| GIF/WebP/other animation | Resize/compress/convert animation | Missing | Static paths reject animation | None |
| Static images | Blur, pixelate or black out chosen areas | Implemented with limits | Engine replaces pixels before every other edit; blur is built from a coarse pixelation, so its output depends only on block averages (core test). Areas are per image in Studio, repeatable `--redact` in the CLI. EXIF is rebuilt from primary fields only, so embedded thumbnails never reach outputs | Contract suite (draw, select, nudge, remove, preview and per-file job requests) and CLI outputs inspected visually. Automatic face detection is not implemented; areas are drawn by hand |
| PDF (up to 256 MB and 5000 pages; password-protected files open with their password) | Inspect; merge; reorder, repeat, delete, extract and rotate pages; split by page, group or range; document details keep/remove/edit; compression (picture re-encoding at three quality levels, or lossless); AES-256 password protection with print/copy permissions; unlock with the known password | Implemented with limits | Pure-Rust engine (lopdf) in the sandboxed worker. 11 core tests, including password round trips and picture recompression. Pictures are re-saved only when the result is at least 10% smaller; masked, colour-keyed and unusual colour spaces are left as they are. Outputs reloaded (with the password when protected) and checked page by page, committed without replacement. CLI protect/unlock/compress confirmed by Poppler `pdfinfo` (AES-256, permissions) and visual comparison. Partial-page results drop bookmarks, form structure and tags. Already-compact PDFs can come out no smaller, and Studio says so | Studio contract suite (Chromium, IPC doubles). Native chooser, drop and installed-bundle PDF runs not yet verified |
| PDF | Page pictures, previews and drag ordering | Implemented with limits | Pure-Rust renderer (hayro, Apache-2.0/MIT) draws lazy page thumbnails and a full-page preview in the worker; nothing is written to disk. Pointer-based reordering with multi-select, undo/redo and keyboard moves; PDF drops through the native drop channel | Contract suite covers pictures, drag, undo, preview and selection with IPC doubles; real-file rendering checked through the worker. Native drop and release-build speed not yet verified |
| PDF | Rasterize to images, extract text/images | Missing | Renderer exists for previews; no export route yet | None |
| PDF | Page numbers, watermarks, crop, page size | Missing | No current engine route | None |
| PDF | OCR/searchable PDF | Missing | Needs bundled engine/languages and validated text layer | None |
| PDF | Repair, content-removing redaction, validated PDF/A | Missing | Must verify semantics; no superficial fallback | None |
| DOCX/DOC/ODT, PPTX/PPT/ODP, XLSX/XLS/ODS | Convert, PDF, text extraction | Missing | Needs reliable offline office adapter and font/layout corpus | None |
| TXT/Markdown/RTF/HTML/EPUB | Convert, PDF, extraction, merge | Missing | Needs explicit supported edges and offline resource policy | None |
| CSV/TSV/JSON/XML/YAML | Format/convert/merge | Missing | Needs typed schema, encoding and entity policy | None |
| Text/data | Encoding conversion | Missing | No route | None |
| MP3/WAV/FLAC/AAC/M4A/OGG/Opus/AIFF | Convert/compress/bitrate/sample rate/channels | Missing | No bundled route | None |
| Same audio | Trim, merge, volume/normalize, silence, fades, batch | Missing | No bundled route | None |
| Same audio | Metadata view/edit/remove | Missing | No bundled route | None |
| MP4/MOV/MKV/WebM/AVI and engine-supported containers | Convert/compress/target size/resolution/frame rate | Missing | No bundled route | None |
| Same video | Trim/split/merge/crop/rotate/flip/speed | Missing | No bundled route | None |
| Audio/video | Extract/remove/replace audio | Missing | No bundled route | None |
| Video/GIF | GIF/video conversion, frames/thumbnails | Missing | No bundled route | None |
| Same video | Subtitle embedding/extraction, metadata removal | Missing | No bundled route | None |
| Same video | Hardware acceleration | Missing | Requires platform/codec-specific reliability evidence | None |
| ZIP/TAR/GZIP/7Z/BZIP2/XZ | Create/extract/inspect/password/batch | Missing | Needs traversal/link/resource/CRC/conflict/cancel tests | None |
| Any regular file | Streaming SHA-256/expected-hash verification | Implemented | Fixed-size reads, source-change/cancel tests; no source writes | macOS worker suite |
| Files/folders | Batch rename, duplicate detection | Missing | Needs collision-safe planning; no automatic deletions | None |
| Files | Split/join, general metadata | Missing | No route | None |
| Mixed supported files | Combined document PDF, ZIP, grouped export | Missing | No route; image batches are separate per-file commits | None |
| macOS Wirl | Chooser/Finder Service → real worker | Implemented | Swift action/geometry checks and native processing suite | Physical chooser permissions/VoiceOver still open |
| AVIF output (still images) | Encode from every static image operation | Implemented with limits | `ravif`/`rav1e` (pure Rust, no assembly) at speed 6; quality 1–100, default 70. 8-bit, alpha kept. Tagged sRGB with nclx, no ICC, so profiled inputs require explicit sRGB conversion. EXIF and selected metadata retention refused; target size not offered. Output is validated by decoding it before the exclusive commit | Engine round trip (exact alpha, RGB within 4 levels), quality and refusal tests; macOS `sips` reads the output with alpha. Installed release engine: a 12 MP photo encodes in about 4.5 s with a 470 MB peak; HEIC→AVIF keeps rotation. No animated AVIF |
| macOS Wirl | Automatic/Hold Shift global drag | Experimental, opt-in | Native observer, new file-drag generation, validated drop payload, cancel tests | Physical Finder/Spaces/scaling/multiple displays open |
| Windows Wirl | Native global integration | Missing | OLE destination API research documented separately | None |
| Linux Wirl | Native global integration | Missing | Wayland destination restrictions documented separately | None |
| Studio | Home/Images discovery with intent search, design system and operation icons, interface scale, persistent local history, settings history, resizable image panels, file ordering/removal, continuous zoom/pan and comparison | Implemented with limits | Chromium/WebKit layout, keyboard and axe contracts; 2048px proxies; specialized PDF/animation panels retain existing layouts | Local macOS bundle installed and visually inspected; worker regression separate from physical Finder/assistive-technology acceptance |
| Website/Studio/Wirl | Appearance | Implemented separately | Shared palette; website/Studio transitions; native Wirl appearance | Cross-process preference synchronization still missing |
| macOS distribution | Install/update local app | Implemented development installer | Staged signature validation and rollback; no clobber | Ad-hoc only; Developer ID/notarization missing |
| Windows/Linux distribution | Installers/tray/file manager | Missing/unverified | Source builds are not installers | None |

No category is marked complete. Next image gates remain HEIC/HEIF on Windows and
Linux, camera RAW, JPEG XL/HEIC output, animated editing, collage templates and sprite sheets, with runtime and
resource acceptance. The engine's typed `capabilities` output is authoritative
for current static conversions. The core tool registry also drives Studio discovery through a generated JSON asset; native selection metadata filters compatible tools. Cross-family admission will extend that registry as engines are integrated. See [architecture](architecture.md) for precise existing
bounds and [Wirl platforms](wirl-platforms.md) for OS APIs and limitations.


## Current native acceptance gaps

The installed macOS bundle passed the image worker regression and image-document
creation/cancellation/close suites. Direct UI inspection confirmed the new Home
catalogue and PDF entry point. These do not establish physical Finder dragging.
The native chooser is now attached to Studio's window. Direct UI acceptance
selected a real PNG, created a PDF and revealed the result in Finder. Native Wirl
preferences opened both on cold start and again on the running background host.
Existing login, appearance and Hold Shift settings were preserved after testing.
A Finder drag attempt landed on the Desktop rather than Wirl; the isolated test
fixture was restored with its original bytes. This does not establish a working
Finder-to-Wirl operation. Physical page dragging, multiple displays and OS
permissions remain open acceptance gates. Do not substitute injected drop events
or processing tests for those checks.
