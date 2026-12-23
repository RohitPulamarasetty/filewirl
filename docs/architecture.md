# Processing architecture

The implemented processing layer has two components:

- `crates/core`: typed operation options, image inspection/transforms, bounded decoding/encoding, streaming checksums and output transactions. It has no UI, network client or shell execution.
- `crates/cli`: the `filewirl` command and a versioned JSON worker interface. Desktop entry points can start short-lived workers instead of loading codecs into an idle UI process.

`filewirl capabilities` reports the implemented routes. Current image support is static JPEG, PNG, WebP, single-page classic 8-bit TIFF, sRGB BMP, ICO and single-frame GIF; WebP encoding defaults to lossless. Explicit lossy WebP uses the statically bundled libwebp 1.5.0 encoder (quality 1–100, lossless alpha, up to 8 million output pixels and 16,383 pixels per side). Encoder access is serialized within a process and cancellable; compressed inputs still use the Rust decoder. ICC and selected EXIF are attached through bounded Rust container writing and validated after encoding. Target-byte compression supports JPEG and explicitly lossy WebP. It tests the requested integer quality range in descending order, measures the complete encoded file including metadata, and retains the first fitting quality at each tested resolution. Optional downscaling samples from the transformed original, brackets a fit by halving dimensions, then performs up to eight spatial refinements while retaining a known-fitting candidate. It can reach 1 × 1 pixels when explicitly allowed; there is no fixed 64-pixel floor. Refinement does not promise the globally optimal resolution across every possible nonmonotonic encoded-size pattern. All candidates stay in memory until the final output has been independently validated, and cancellation remains cooperative during C encoding and between trials. JPEG supports quality and target-byte compression. Resize keeps proportions by default, supports pixel bounds or whole percentages, and uses alpha-aware linear-light resampling after orientation normalization. Exact dimensions explicitly allow distortion; enlargement requires opt-in. Output dimension, pixel and working-memory limits apply before resampling. Supported RGB matrix/TRC profiles are resized in their own linear-light colour space and retained byte-for-byte. JPEG backgrounds are chosen in sRGB and mapped into the source colour space before linear-light compositing. Colour adjustments apply exposure, saturation/grayscale and contrast in linear light after cropping, resizing, rotation and flips. Grayscale uses normalized ICC PCS-Y luminance, with sRGB used for untagged images; contrast pivots around 18% linear grey. Exposure is limited to ±5 EV; contrast and saturation to ±100. Alpha is retained. Cropping uses oriented input pixels, before resize, rotation and flips. The rectangle must fit each input; no implicit clipping or padding occurs. Pixel cropping retains transparency and supported RGB ICC data without resampling. Studio provides a real-image crop overlay, locked aspect presets and keyboard-editable pixel fields, while Wirl exposes a coordinate dialog. Canvas sizing and borders apply after geometry and colour adjustments, with nine anchor positions, explicit edge clipping for smaller canvases and linear-light alpha compositing for coloured backgrounds. Borders retain original samples and map chosen sRGB colours to the retained profile. Image watermarks apply after canvas/borders, before text. The native chooser stores the attachment behind an opaque token; renderer settings contain no paths. The trusted worker request carries the selected path separately. Overlays use the same bounded static-image admission, normalize orientation and supported RGB profiles to sRGB, resize with premultiplied alpha in linear light, then map into the base image profile for compositing. Width is a percentage of the finished image, constrained by available height/margins; enlargement requires opt-in. Combined working-buffer guards apply, and observable attachment changes abort before writing. The selected image is read-only. Text watermarks apply after canvas and borders, before JPEG flattening. The bundled renamed OFL Filewirl Sans font is shaped with Rustybuzz and rasterized locally; missing glyphs, more than eight lines, over 512 characters and text extending past the requested margin are explicit errors. Glyph coverage is combined before opacity, then composited once in linear light, mapping the chosen sRGB text colour into the retained profile. The CLI exposes `--watermark-text`, size, opacity, anchor, margin and colour; Studio uses the same typed settings. Bounds apply before allocation. Outputs omit EXIF/XMP by default; supported EXIF groups can be explicitly retained. Supported RGB ICC data is retained unless the user explicitly chooses sRGB conversion; BMP stores sRGB samples without ICC data.

Animation, multipage inputs, 16-bit/HDR images, non-RGB profiles are rejected. LUT/HDR, malformed and non-invertible profiles remain unavailable for colour edits, while pixel-only edits retain the existing supported RGB profile data. TIFF directory chains, SubIFDs and DNG inputs are rejected instead of silently selecting a page. BMP linked, embedded or custom colour headers are rejected without loading profile paths. Explicit sRGB conversion is required when exporting a profiled source to BMP; colours and alpha are converted before editing, and the result reports profile conversion separately from retention. TIFF ICC data uses a separate bounded directory read so tiny raster limits cannot hide metadata. Encoders use a bounded seekable buffer. These limitations are explicit errors, not silent flattening or profile removal. File extensions are checked against detected content. Default source and encoded-output limits are 128 MiB, decoded allocation is capped at 256 MiB, dimensions at 16,384 pixels per side and 40 megapixels total. Transform buffers have an additional bound. These checks are not an OS sandbox.

## Output transaction

Read the original → decode/transform → encode with byte bounds → decode and validate format/dimensions → check source changes → write a private temporary file beside the destination → sync → commit without clobbering existing paths.

A collision retries with a numbered name such as `photo-1.webp`. Existing originals, outputs, directories and symlinks are never overwritten. Temporary output cleanup belongs to its owning handle. Each file in a batch has an independent result; the batch is not a multi-file atomic transaction.

Target-size JPEG search keeps a measured candidate under the requested limit. Reducing dimensions requires an explicit option. A final byte count and decode precede commitment; impossible limits fail without a completed output.

## Workers and cancellation

`filewirl worker` accepts one typed protocol-1 JSON request on stdin, bounded to 4 MiB. It emits newline-delimited stage and completion/failure events on stdout. Unknown fields and protocol versions are rejected. Options are validated again in the core. There are no arbitrary engine commands or remote URLs in this protocol.

The CLI uses a private per-user OS file lock to admit one processing job across parent interfaces. Waiting jobs can cancel; the OS releases the lock on process exit. Input paths and content are not written into the lock. Ctrl-C/SIGTERM request cooperative cancellation; the pipeline checks between stages and encoder attempts. An individual codec call may finish before noticing cancellation. Completion is reported only after commit; a cancellation arriving after that point does not undo a valid result.

## Native macOS shell

`apps/macos` is an AppKit menu-bar process. It inspects selected files asynchronously before constructing the available Wirl actions. The chooser and Finder Service open a keyboard-accessible panel; optional Hold Shift or Automatic drag mode uses a nonactivating panel and native file-URL drop registration. Drop payloads must match the inspected selection. The experimental gesture is disabled by default.

Each operation starts the bundled CLI through Foundation Process with fixed executable and argument arrays, a minimal environment and bounded JSON output/diagnostics. No shell interprets filenames. One serial batch reports real worker stages and result paths, with cancellation forwarded to its child. No webview or codec is resident in the idle shell. The macOS build script packages the worker, optimized brand derivatives and license notices into a locally signed development bundle.

Automated checks cover action availability, radial geometry and cancellation before process launch. A native button-to-worker conversion has been tested on Apple silicon. Finder gestures, protected-folder chooser access, VoiceOver, multiple displays/Spaces and signed distribution require further interactive validation. Compilation and geometry tests do not establish that integration evidence.

Experimental drag Wirl installs a mouse observer only after opt-in.
Disabling it removes observation and its polling timer; ordinary startup does
not access the drag pasteboard for this feature. Failed observer registration
leaves the gesture disabled and the file chooser remains available.

## Studio workspace

`apps/studio` compiles Svelte/TypeScript assets into a separate Tauri 2 process, opened on demand by the menu-bar host. It exits when its window closes. The embedded macOS bundle shares the outer app’s worker; standalone Studio uses a sibling worker. Engine paths come from the bundle layout, never renderer input, shell lookup or an environment override.

The native chooser issues opaque selection tokens. Renderer commands accept tokens and typed image options; input paths are omitted from serialized selections. The capability list allows only workspace commands and native theme selection, with no general filesystem or shell API. A restrictive content policy disallows remote content. Previews filter supported 8-bit RGB matrix/TRC profiles in linear source RGB with premultiplied alpha, normalize orientation on the smaller raster, then convert to display sRGB using relative-colorimetric rendering. Exact area sampling uses one pixel accumulator rather than a full floating-point source copy; thumbnails never enlarge the input. Main previews fit within 2048 × 2048 pixels, list thumbnails within 96 × 96, and encoded PNG previews are bounded to 20 MiB before allocation. These are preview samples, not full-resolution editing buffers. LUT profiles and HDR transfer functions are unavailable. Preview conversion changes no saved pixels or profiles. Previews use bounded regular-file reads, profile-table limits and decode limits; one blocking preview owns admission until it finishes. Main previews and visible-only thumbnails share a serial frontend queue; waiting main previews take priority. Stale frontend preview requests cannot replace the current selection. The in-memory LRU holds at most 64 entries and 12 Mi characters of data URIs and resets on new selection/clear; this is not an overall process-memory limit. Zoom is relative to preview pixels, with Fit and 50–400% controls; scroll/touch pans, and the Center button supports arrow-key panning. Crop mode retains its unzoomed coordinate view. Processing uses the same serial worker protocol and per-user admission lock as Wirl.

Edit trials use the same validated worker conversion and shared UI settings as Save. The narrow `preview_edits` command accepts one original token, typed options and an optional watermark token; it rejects export-folder attachments. A host-created temporary directory owns the encoded trial, then the bounded display renderer returns a PNG data URI and the actual trial dimensions/byte count. The directory is explicitly removed before the response or job-admission release, including worker failure/cancellation. A trial creates no saved-result token or Reveal action and preserves existing saved results. One cancellation signal covers both the worker and display renderer; close waits for job cleanup. The frontend queue also serializes trials with thumbnail/main preview decoders. Settings changes mark a trial stale; Save processes the current originals again rather than treating an old preview as a saved file. Neither byte equality nor source identity is guaranteed if inputs change between Preview and Save.

Studio provides image format, quality, target-byte, resize, rotation and flip controls, per-file batch results, on-demand previews, cancellation and native reveal. A sun/moon toggle saves appearance locally; Settings → Appearance → Follow system restores OS appearance. Home lists working tools, grouped navigation keeps GIF tools with images, and Settings explains output defaults, privacy and shortcuts. Website and Studio share a 480 ms circular reveal with reduced-motion and unsupported-WebView fallbacks. Studio checks native window focus: active views use the circular reveal; inactive views use a bounded surface fade because their animation clocks may be throttled. Native window chrome follows the selected appearance through Tauri. The About dialog provides the software license and packaged third-party notices. Actual native-webview IPC, output pixels, cancellation and close-during-encoding have been exercised on Apple silicon macOS. Browser mock tests establish UI behavior only. Native chooser permissions, assistive technology, Windows/Linux GUI integration and release packaging need separate acceptance; Linux portal dependencies also need maintenance review before distribution. This section describes the image workspace; the other tool categories are listed in the capability matrix.

Studio’s file utility workspace hashes any regular file through the same worker
and admission lease as image jobs. The chooser issues opaque input tokens;
renderer paths are rejected. SHA-256 uses 64 KiB reads, reports byte progress,
and checks cancellation between reads. Observable size, modification-time and
(on Unix) file-identity changes invalidate the result; this is a best-effort
change check, not a filesystem snapshot. No source or checksum sidecar is written.
Expected hashes are compared locally; a matching hash alone does not establish
that a file is trustworthy.

Studio image drops enter through Tauri’s native root-window drag events. Only a completed drop starts inspection; hovering does not open files. Validation runs away from the UI thread, shares chooser/job admission, and replaces the entire selection only on success. A typed channel returns selection tokens and status, with cancellation retaining the previous selection/results. It adds no general filesystem, shell or event-listening permission. Native event-injection tests verify the channel/workspace/worker route; physical Finder drags and protected-folder consent still need separate runtime acceptance.

Image pages show the selection in their heading: a count with stacked thumbnails, **Clear** and **+ Add images**. The count expands into a list of names, formats, dimensions and sizes, where single files can be removed. Removing or clearing changes only the in-memory selection: files on disk, finished outputs, History, favourites and settings are untouched. Removing the last file clears the selection. PDF tools, Combine, Split and Images to PDF show the count with **Clear** beside their Add button; in PDF tools, unsaved page edits need a second click (**Discard and clear**) before they are dropped.

Studio accepts `--open FILE...` to select images without starting processing. These native arguments share asynchronous drop inspection, cancellation and atomic selection admission. Invalid command-line Unicode is rejected with an error. Completed images can be compared with their originals using scaled previews, actual pixel dimensions and measured file sizes; unsupported profiles remain unavailable for previews.

Image exports default to the source folder. Studio can instead select an existing folder through a native chooser; the renderer sees an opaque token and folder name. The host validates the worker result against the selected destination. Filename templates support `{name}`, `{width}`, `{height}`, `{format}` and `{n}` in a single expansion pass, with final encoded dimensions and batch-order sequence numbers. Path separators, control characters, unknown placeholders, reserved filename characters/device names and stems over 240 UTF-8 bytes are rejected. Extensions are added by the selected encoder. Collisions, including symlinks, use the existing exclusive numbered-copy commit; originals and existing destination files are never replaced. Invalid batch sequence ranges are rejected before processing. The CLI uses `--output-dir`, `--name-template` and `--start-number`.

Read-only colour-palette extraction runs in the same admitted offline worker. It converts supported RGB profiles to sRGB, ignores fully transparent pixels and weights visible colour coverage by alpha. A fixed 32,768-bin histogram and at most 16 deterministic clusters bound the analysis state; colours are approximate dominant sRGB values rather than a list of every source colour. Empty transparent images return no swatches. Original files and metadata are unchanged; observable source changes abort the result. Studio accepts original/saved-result tokens and provides selectable hex values; the CLI exposes `palette INPUT --colours N` (1–16).

Image metadata inspection is read-only and uses the shared worker. It reports up to 256 EXIF/TIFF fields, marks truncated values, identifies GPS metadata and reports colour-profile presence. Text values have bounded display sizes; binary values show their size. Before parsing, container boundaries, PNG EXIF CRC, directory cycles, entry counts, pointer types and aggregate value allocation costs are checked. Embedded EXIF blocks are limited to 4 MiB; TIFF is parsed from its borrowed file bytes with individual values capped at 4 MiB, eight directories, 512 entries per directory, 1,024 total entries and an 8 MiB aggregate value-cost bound including ASCII vector overhead. These are parser bounds, not an OS process-memory sandbox.

Retention is opt-in for primary-image artist/copyright/description, common camera/lens/exposure fields, original/digitized capture dates and their offsets/subseconds, and standard GPS fields (including GPS timestamps). ICC policy remains separate. Selected packets omit thumbnails, opaque camera notes, stale dimensions, source colour-space hints and unrelated metadata; orientation is regenerated as normal. Supported fields are rebuilt into a bounded 60 KiB packet rather than copying the source metadata blob. JPEG, PNG and WebP attach that packet; TIFF writes verified uncompressed 8-bit strips with the selected fields and original RGB profile. Output metadata is validated, and JPEG/WebP target-byte search includes its encoded size. BMP retention is rejected before processing. The CLI provides `metadata INPUT` and `--keep-authorship`, `--keep-camera`, `--keep-capture-time`, `--keep-gps`. Malformed or unsupported selected fields fail without output creation; metadata removal does not require copying them.

PNG output exposes Fast (the existing default), Balanced and High encoding effort through the CLI, worker and Studio. The pinned PNG encoder uses adaptive filtering with the corresponding DEFLATE preset; effort changes no raster samples, ICC handling or selected-EXIF policy. Other output formats reject this option. Receipts and capabilities report actual supported settings. Output uses the same bounded writer, decode/metadata validation and exclusive commit as other conversions; cancellation is checked at safe encoding checkpoints. Higher effort is not a guarantee of smaller files or a global optimization search, and no palette/bit-depth reduction is claimed. Edit previews measure the encoded trial before export.

ICO imports choose the largest image area, then bit depth, with stable directory-order ties. The bounded directory holds at most 64 nonoverlapping images; dimensions are 1–256 pixels and each payload is at most 8 MiB. PNG-backed entries must be 8-bit RGBA with matching directory dimensions and pass normal PNG colour/animation checks. The selected PNG decoder forwards ICC/EXIF/orientation; classic DIB entries accept verified uncompressed/bitfield layouts, standard palettes and sRGB colour headers, without external profiles. The [documented Windows alpha rules](https://devblogs.microsoft.com/oldnewthing/20101021-00/?p=12483/) distinguish all-zero legacy 0RGB from true alpha blending. Legacy AND masks are applied; true alpha is not overridden by compatibility masks. Background-dependent XOR/inverting masks fail during decoding rather than becoming misleading transparent pixels. Other representations stay in the untouched original. Studio states its largest-image import policy; quick native ICO gestures expose explicitly labelled format conversion, while same-format editing uses Studio.

ICO output uses PNG-backed RGBA images. The CLI supports `--icon-sizes 16,32,48,64,128,256`; Studio offers editable sizes, transparent centred containment and opt-in enlargement. At most 16 distinct square sizes are accepted. Without a size list, a single current-size image must already fit within 256 pixels. ICC/EXIF export retention is unavailable; profiled input requires explicit sRGB conversion. Every encoded representation is decoded before exclusive output commit, with bounded per-frame/container writers and cancellation checkpoints. Preview, metadata inspection, palette extraction and normal image transforms use the selected representation. Legacy RLE, cursor files, custom DIB colour profiles and background-dependent mask rendering are outside the supported set; Windows shell/runtime acceptance remains separate.

GIF static operations accept one full-canvas image with square pixels, at most 12 million pixels, valid bounded colour tables and complete GIF87a/89a framing. Multiple frames, offset/partial-canvas images, text graphics, input-wait controls and embedded ICC applications are rejected before raster decoding. Static operations never select an animation poster silently. Export quantizes to at most 256 colours using NeuQuant (speed 10); colours can change. Binary transparency is retained, including correction for opaque pixels assigned to a transparent palette entry. Partial alpha requires an explicit threshold (1–255) or a linear-light matte. Studio defaults to a labelled cutoff of 128; CLI/API defaults reject partial alpha. GIF cannot retain ICC/EXIF; profiled sources require explicit sRGB conversion. The same validation, exclusive commit, cancellation and temporary edit-preview cleanup apply. Static operations continue to reject animation; the separate animation inspector and selected-frame extraction do not silently select a poster.

Static GIF decoding reads one bounded indexed frame before restoring the four interlace passes and expanding the verified palette. This avoids the upstream [small interlaced row-buffer truncation issue](https://github.com/image-rs/image-gif/pull/232) without modifying the pinned codec or ignoring decoder errors. Out-of-range palette indices are errors. Interlaced/noninterlaced Pillow fixtures and row-order tests exercise the path independently of the export encoder.

GIF animation inspection reports bounded frame geometry, raw centisecond timing as milliseconds, disposal, transparency/interlace flags and the stored repeat count (absent means play once; zero means repeat forever). It validates framing without decompressing every frame. Limits are 200 frames, 12 million canvas pixels and 100 million canvas pixels across all frames. Visual text extensions, input-wait controls, non-square pixels and embedded ICC remain unsupported. These are allocation/work bounds, not an operating-system memory sandbox.

Frame extraction uses an explicit zero-based API index; the CLI `extract-frame INPUT --frame N` and Studio use one-based frame numbers. The decoder streams bounded indices through the selected frame, expands checked local/global palettes, restores interlace order and composites offsets with keep/background/previous disposal. Its web-style policy starts on a transparent canvas and clears background disposal to transparency; it ignores the legacy logical background colour. Desktop decoders can differ on opaque background disposal and first-frame restore-previous. Independent Chromium WebCodecs comparisons cover all three disposal modes, first-frame Previous, local palettes, offsets and transparent/opaque sources; independent Pillow comparisons cover the transparent fixture path. No automatic playback or timing normalization is implied.

`animation-info` is read-only. Selected-frame PNG extraction validates a decoded output against the composited canvas before the normal exclusive commit, adds a frame number and preserves collisions and the original. Source metadata and animation are omitted. Native animation chooser tokens are isolated from static-image and file-utility tokens; the webview receives no source/output paths. Preview is bounded to 2048 pixels, saves use the same worker contract, active-job cancellation/close waits apply, and completed outputs remain revealable. Full-animation editing, assembly and playback are still unavailable.

All-frame extraction streams the same compositor into a private same-parent folder. Each PNG is decoded against its composited raster and read back from its staging handle after flush; the bounded `frames.json` manifest records raw delays, repeat count, canvas policy and measured PNG bytes. Total PNG plus manifest bytes are capped at 512 MiB. The complete directory is committed using an exclusive OS move: macOS `renamex_np(RENAME_EXCL)`, Linux [`renameat2(RENAME_NOREPLACE)`](https://man7.org/linux/man-pages/man2/rename.2.html), or Windows [`MoveFileExW` without replacement or copying](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw). An unsupported filesystem fails rather than falling back to replacing an empty directory. Collision suffixes preserve existing files, directories and symlinks. Cancellation after a verified staged frame and late decode failures remove the private stage before returning. Completed folders are single result tokens; no frame path is accepted from the renderer.

The CLI provides `extract-frames INPUT [--output-dir EXISTING_DIRECTORY]`; Studio saves beside the original. Frame progress reports completed validated stages, not predicted time. Tests cover competing exports, empty-directory/file/dangling-link conflicts, late malformed input, mid-stage cancellation and measured output bytes. Independent Chromium comparisons check every grouped PNG against the selected-frame output and GIF decoder; native macOS button-to-worker folder export uses separate Pillow frame comparisons, and cancellation/close tests stop after the first verified staged PNG. Windows/Linux core filesystem tests are separate from GUI runtime acceptance.


### Bounded raster resampling

Resize uses separable Lanczos filtering on linear-light, premultiplied colour
samples. Filter coefficients and source-row transfer curves are prepared once;
a bounded cache retains horizontal rows rather than a full floating-point copy
of the source image. Source/destination raster estimates, filter bookkeeping and
at most 32 MiB of cached rows must fit the 256 MiB working-raster budget. This
allows admitted larger images to downscale without requiring a full float raster.
It is not a limit on total worker RSS: compressed inputs and encoder allocations
remain separate, bounded resources.

Colour channels are unpremultiplied using the un-clipped filtered alpha before
alpha is clamped for output. Invisible RGB cannot bleed into visible pixels, and
Lanczos alpha overshoot does not brighten edge colours. Cancellation is checked
during coefficient construction and source/destination row processing.

See [native Wirl integration](wirl-platforms.md) for the implemented drag modes,
platform APIs, supported fallbacks and remaining physical acceptance tests.

### Static SVG input

Self-contained UTF-8 SVG is an input-only format in the same typed conversion
registry as raster images. `resvg`/`usvg` 0.48.1 render sRGB at natural document
dimensions and 96 DPI before existing pixel edits. All seven raster outputs,
preview/trial encoding, metadata removal, colour palette, mixed image batches
and collision-safe exports use the existing pipeline. SVG output, vector-aware
rescaling and SVGZ are not advertised. Increasing dimensions resamples the
natural-size raster and requires the normal enlargement option.

Default engine features for system fonts, memory-mapped fonts, compressed SVG
and raster-image loading are disabled. Both image resolvers are independently
replaced with deny callbacks; no engine path can resolve arbitrary local files.
A streaming XML token pass rejects DTDs/entities and nesting beyond 32 levels
before DOM construction. Source XML is limited to 4 MiB/20,000 nodes. Duplicate
IDs, cyclic/missing use references and a projected expansion above 100,000 nodes
are rejected before usvg conversion. Raster admission is at most 12 million
pixels/16,384 per side. A conservative layer/filter work estimate must fit the
existing 256 MiB raster budget. This is admission accounting, not an OS memory
sandbox or a total worker RSS guarantee.

Scripts, events, foreign HTML, image/feImage elements (including data images),
external references, linked stylesheets, CSS imports/fonts/escapes, SMIL and
recognized CSS animation declarations are explicit errors. They are not silently
removed into a misleading successful conversion. Supported local definitions,
use references, gradients, clips, masks and transforms stay inside the document.
Text uses only the bundled Filewirl Sans; unavailable glyphs fail. Studio states
this substitution policy and recommends outlining lettering for exact fonts.
SVG rendering is a static subset of browser SVG, not a browser-layout guarantee.

The renderer call is synchronous inside the worker. Cancellation is checked
before/after decoding and at existing processing checkpoints; it cannot interrupt
an individual resvg call. Source preservation, output validation and exclusive
commit are unchanged. Independent Chromium comparisons cover a generated static
corpus with full-raster channel tolerance 1; they are not universal rendering
fidelity evidence. Native tests separately cover SVG selection/drop-token
admission, previews/trials, mixed batches, Wirl PNG conversion and cancellation.


## Image documents

`images-to-pdf` and the typed `images_to_pdf` worker request use the same bounded
static-image decoder as normal edits. Inputs are reopened, orientation normalized,
and supported RGB profiles converted to sRGB; embedded images have an ICCBased
sRGB colour space and lossless soft masks. Source EXIF/GPS/XMP is omitted. Optional
PDF title/author uses UTF-16BE. JPEG image compression requires an explicit choice.
A4/A3/A5/Letter/Legal, original-size and custom pages share one pure layout planner
with Studio: ordered/rotated images, fit/fill/stretch, nine anchors, margins,
spacing, grids and page numbers. Original-size DPI changes physical page size,
not pixels. Existing PDFs are not accepted by this image workflow.

Images decode one at a time. Compressed document streams remain in memory; the
estimated working set is bounded by the existing 256 MiB image budget and document
streams/output by 128 MiB. These conservative implementation bounds prevent
uncontrolled allocation; streaming PDF object storage is future work. There is no
image-count subscription/quota. Worker requests are limited to 4 MiB, so very long
path lists can require separate jobs. PDF pages stay within the 200-inch PDF page
limit. Static-format, SVG resource/font and profile restrictions still apply.

lopdf 0.48.0 (MIT, default features disabled) serializes and reopens the private
same-volume staged file. Validation checks page boxes, resources, exact content
and image-stream hashes, lossless RGB/alpha hashes and independently decoded JPEG
dimensions. Individual PDFs stage in a private directory and publish together via
exclusive rename. Late errors/cancellation discard that entire directory; originals
and existing destinations are never replaced. Cancellation remains cooperative
between native codec/deflate checkpoints. PDFKit acceptance separately renders the
PDF into an explicit sRGB context and checks pixels, order, text and metadata.

The core's `tool_capabilities` records drive the generated Studio registry, checked
by `sync-tool-registry.py --check` during native builds. Compatibility is resolved
from trusted selected-file inspection. Renderer inputs and results use opaque
tokens; file paths stay native. The layout preview retains only the visible page,
uses bounded thumbnail pixels and never substitutes previews for original exports.

## Combine images

`combine_layout` computes every slot, scaled size and clip offset; the Studio
preview draws those cells with scaled proxies and the same bundled label face,
and `combine_images` writes from the identical geometry. Inputs are inspected
first, so an impossible sheet fails before any decoding, then decoded, resized
and placed one at a time onto a single canvas bounded by 40 megapixels and
16,384 pixels per side. There is no fixed image-count quota: automatic sizes are
reduced until the sheet fits, explicit sizes are honoured exactly or refused,
and a structural ceiling of 10,000 inputs and the 4 MiB worker request bound
the request itself. Each input is checked for changes after reading. JPEG output
is flattened onto the chosen background. The result is published beside the
first input or in a chosen folder with the usual no-clobber commit. Studio
drops add to the current selection while Combine is open. Wirl offers
“Combine” for two or more colour-safe images and writes a PNG row.

## Split image

`split_layout` turns the oriented image size into tile rectangles: a grid
spreads leftover pixels so tiles differ by at most one pixel, and fixed tile
sizes leave smaller tiles at the right and bottom edges. Studio draws those
rectangles over a scaled preview, and `split_image` cuts the same rectangles
from one decoded sRGB raster. Each tile is encoded, decoded back and checked
(exact pixels for PNG) before it is written into a private staging folder on
the destination volume; the folder is then published with the exclusive
directory commit, so cancellation or failure leaves nothing behind. Tiles are
named `<name>-rNN-cNN` with enough padding to sort in reading order. JPEG tiles
are flattened onto a chosen colour. At most 10,000 tiles and 512 MiB of tile
data are written, and the source is checked for changes before publishing.

## Modern image formats

AVIF, JPEG XL and JPEG 2000 are detected from their content, not their
extension, and enter the same `decoder()` path as other inputs. Every pixel
operation therefore accepts them. Each format exposes a lazy decoder:
- Its size and colour come from container headers.
- AVIF sizes are checked from both `ispe` and the AV1 sequence header.
- Pixels are decoded only when an operation needs them.
- The decoded size must equal the declared size.

Colour handling:
- An embedded ICC profile is passed to the shared colour pipeline.
- AVIF nclx colour is accepted for sRGB/BT.709 and Display P3.
- HDR transfer functions, CMYK and other colour spaces are refused rather than approximated.
- Samples deeper than 8 bits are reduced to 8 bits.

Container rules:
- AVIF `irot` and `imir` are applied. EXIF orientation is ignored inside HEIF containers, as the specification requires.
- Apple encoders label the AVIF alpha plane with the HEVC auxiliary URN. Filewirl relabels it in a private copy, adjusting box sizes and item offsets, so transparency is kept instead of dropped.
- Image sequences (`avis`) and animated JPEG XL are refused, so animation is never silently reduced to one frame.
- A JPEG 2000 codestream must end with its end-of-codestream marker. Progressive decoding would otherwise turn a truncated file into a blurred image.

EXIF is read from:
- AVIF `Exif` items via `iinf`/`iloc`;
- JPEG XL `Exif` boxes;
- JPEG 2000 `JpgTiffExif->JP2` UUID boxes.

It is used for inspection, location removal and selected retention.

Brotli-compressed JPEG XL metadata is refused for inspection and retention. It is not reported as absent. Conversions that keep no metadata are unaffected.

Third-party parsing and decoding runs inside `catch_unwind`, so an internal assertion on a malformed file becomes an error. The AV1 decoder is reached through a C-ABI entry point where a panic aborts instead. AVIF pixels are therefore decoded only in the worker process:
- Jobs already run there.
- Studio routes AVIF previews through a worker `preview` request (`decodes_out_of_process`).
- A damaged file ends that worker with "The file could not be processed."
- No partial output is left.

None of the three formats can be written yet.

### Platform codecs and process isolation

HEIC/HEIF goes through `system_codec`, a small interface with one function per direction. Decoding:
- takes bytes that Filewirl's own parser has already admitted;
- returns 8-bit pixels at the clean-aperture size, before `irot`/`imir`, in a colour space the caller names. Filewirl applies the rotation and mirroring itself.

Encoding takes 8-bit sRGB pixels and a quality and returns a HEIC file. The export then reads that file back through the same parser and decoder before the exclusive commit, as for every format. `Format::outputs()` lists HEIC only where `heif_encode_available()` confirms the system can write it (on macOS, ImageIO listing `public.heic`).

Backends by platform:
- **macOS:** uses ImageIO.
- **Windows:** Windows Imaging Component with the HEIF/HEVC extensions.
- **Linux:** a run-time-loaded system libheif.

Where a system has no codec, the operation reports `codec_unavailable` with an explanation. Registry metadata stays platform-neutral; the engine refuses a HEIC file at open time where no codec exists.

What runs where:
- **Studio, in-process:** only header parsing and pure-Rust decoders (`image`, resvg, jxl-oxide, hayro). Their panics are caught by `catch_unwind` or the blocking-task join.
- **Worker only:** formats whose pixels need C or system code (AVIF and HEIC/HEIF), selected by `decodes_out_of_process`. This covers both previews and exports. All encoding, including the system HEIC encoder, happens in exports, which Studio always runs in the worker.
- **Wirl:** never links the engine. It drives the same worker binary.

A worker that faults returns "The file could not be processed." Its staged outputs are never published, and originals are read-only inputs throughout.

## Documents, spreadsheets, data, archives, audio and video

`crates/core/src/files` holds one module per family, behind a single
`file_tool` worker operation (`{"operation":"file_tool","tool":…,"inputs":[…],
"output_dir":…,"options":{…}}`) and a `file_inspect` operation that reports a
file's family, format and facts (pages, sheets, entries, duration, tracks).
Studio's Files workspace keeps opaque ids for chosen files, as the image and
PDF workspaces do; paths never reach the web view.

- **Documents** (`doc.rs`, `office.rs`, `document.rs`, `pdf_writer.rs`): every
  reader produces one structured model, and every writer consumes it, so any
  input reaches any output. Packages are ZIP files read in memory with bounded
  parts; XML is parsed without DTDs or external entities.
- **Spreadsheets** (`sheet.rs`): typed cells from calamine or the CSV reader;
  XLSX written with rust_xlsxwriter.
- **Data** (`data.rs`): conversion through ordered JSON values; every output is
  parsed again before it is published.
- **Archives** (`archive.rs`): untrusted input, normal path components only,
  entry, size and ratio limits, staged folder published whole.
- **Audio and video** (`media.rs`): symphonia decodes in streaming blocks into
  the processing chain and a WAV writer. Encoders that are not pure Rust
  (`afconvert`, `avconvert` on macOS) run as child processes with a cleared
  environment on a private staging path and can be cancelled; their output is
  decoded or parsed again (duration, tracks) before the exclusive commit.
- **Phone video** (`files/system_video.rs`, `avf.rs`, `mf.rs`,
  `system_frames.rs`, the job choice in `video.rs`): the bundled engine has no
  H.264, HEVC or AAC decoder. For each video job `job()` picks, in order, the
  bundled engine (when it can open every input and write the target); the
  system's decoders (AVFoundation or Media Foundation), whose uncompressed
  pictures are piped into the bundled engine as a temporary Motion JPEG movie,
  only for the part of the video the job needs; or an FFmpeg the person
  installed, run for the whole job with the same arguments. Windows' encoders
  are reached through the engine (`h264_mf`, `aac_mf`); on a Mac the edited
  movie goes to Apple's `avconvert`. When no route works, the error names the
  codec and what to install. Results are decoded again by
  whichever program can read the codec back before they are published. AAC
  sound is decoded in pure Rust. Media Foundation entry points are loaded at
  run time so Windows N editions still start.

Each module publishes through the same no-clobber commit as images, and a
zero-byte or unreadable result is an error, not a saved file. The
[cross-platform plan](cross-platform.md) lists which parts depend on macOS.
