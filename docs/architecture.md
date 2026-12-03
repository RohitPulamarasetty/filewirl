# Processing architecture

The implemented processing layer has two components:

- `crates/core`: typed operation options, image inspection/transforms, bounded decoding/encoding, streaming checksums and output transactions. It has no UI, network client or shell execution.
- `crates/cli`: the `filewirl` command and a versioned JSON worker interface. Desktop entry points can start short-lived workers instead of loading codecs into an idle UI process.

`filewirl capabilities` reports the implemented routes. Current image support is static JPEG, PNG, WebP, single-page classic 8-bit TIFF and sRGB BMP; WebP encoding is lossless. JPEG supports quality and target-byte compression. Resize keeps proportions by default, supports pixel bounds or whole percentages, and uses alpha-aware linear-light resampling after orientation normalization. Exact dimensions explicitly allow distortion; enlargement requires opt-in. Output dimension, pixel and working-memory limits apply before resampling. Supported RGB matrix/TRC profiles are resized in their own linear-light colour space and retained byte-for-byte. JPEG backgrounds are chosen in sRGB and mapped into the source colour space before linear-light compositing. Colour adjustments apply exposure, saturation/grayscale and contrast in linear light after cropping, resizing, rotation and flips. Grayscale uses normalized ICC PCS-Y luminance, with sRGB used for untagged images; contrast pivots around 18% linear grey. Exposure is limited to ±5 EV; contrast and saturation to ±100. Alpha is retained. Cropping uses oriented input pixels, before resize, rotation and flips. The rectangle must fit each input; no implicit clipping or padding occurs. Pixel cropping retains transparency and supported RGB ICC data without resampling. Studio provides a real-image crop overlay, locked aspect presets and keyboard-editable pixel fields, while Wirl exposes a coordinate dialog. Canvas sizing and borders apply after geometry and colour adjustments, with nine anchor positions, explicit edge clipping for smaller canvases and linear-light alpha compositing for coloured backgrounds. Borders retain original samples and map chosen sRGB colours to the retained profile. Text watermarks apply after canvas and borders, before JPEG flattening. The bundled renamed OFL Filewirl Sans font is shaped with Rustybuzz and rasterized locally; missing glyphs, more than eight lines, over 512 characters and text extending past the requested margin are explicit errors. Glyph coverage is combined before opacity, then composited once in linear light, mapping the chosen sRGB text colour into the retained profile. The CLI exposes `--watermark-text`, size, opacity, anchor, margin and colour; Studio uses the same typed settings. Bounds apply before allocation. Outputs omit EXIF/XMP. Supported RGB ICC data is retained unless the user explicitly chooses sRGB conversion; BMP stores sRGB samples without ICC data.

Animation, multipage inputs, 16-bit/HDR images, non-RGB profiles are rejected. LUT/HDR, malformed and non-invertible profiles remain unavailable for colour edits, while pixel-only edits retain the existing supported RGB profile data. TIFF directory chains, SubIFDs and DNG inputs are rejected instead of silently selecting a page. BMP linked, embedded or custom colour headers are rejected without loading profile paths. Explicit sRGB conversion is required when exporting a profiled source to BMP; colours and alpha are converted before editing, and the result reports profile conversion separately from retention. TIFF ICC data uses a separate bounded directory read so tiny raster limits cannot hide metadata. Encoders use a bounded seekable buffer. These limitations are explicit errors, not silent flattening or profile removal. File extensions are checked against detected content. Default source and encoded-output limits are 128 MiB, decoded allocation is capped at 256 MiB, dimensions at 16,384 pixels per side and 40 megapixels total. Transform buffers have an additional bound. These checks are not an OS sandbox.

## Output transaction

Read the original → decode/transform → encode with byte bounds → decode and validate format/dimensions → check source changes → write a private temporary file beside the destination → sync → commit without clobbering existing paths.

A collision retries with a numbered name such as `photo-1.webp`. Existing originals, outputs, directories and symlinks are never overwritten. Temporary output cleanup belongs to its owning handle. Each file in a batch has an independent result; the batch is not a multi-file atomic transaction.

Target-size JPEG search keeps a measured candidate under the requested limit. Reducing dimensions requires an explicit option. A final byte count and decode precede commitment; impossible limits fail without a completed output.

## Workers and cancellation

`filewirl worker` accepts one typed protocol-1 JSON request on stdin, bounded to 64 KiB. It emits newline-delimited stage and completion/failure events on stdout. Unknown fields and protocol versions are rejected. Options are validated again in the core. There are no arbitrary engine commands or remote URLs in this protocol.

The CLI uses a private per-user OS file lock to admit one processing job across parent interfaces. Waiting jobs can cancel; the OS releases the lock on process exit. Input paths and content are not written into the lock. Ctrl-C/SIGTERM request cooperative cancellation; the pipeline checks between stages and encoder attempts. An individual codec call may finish before noticing cancellation. Completion is reported only after commit; a cancellation arriving after that point does not undo a valid result.

## Native macOS shell

`apps/macos` is an AppKit menu-bar process. It inspects selected files asynchronously before constructing the available Wirl actions. The chooser and Finder Service open a keyboard-accessible panel; optional Shift-drag uses a nonactivating panel and native file-URL drop registration. Drop payloads must match the inspected selection. The experimental gesture is disabled by default.

Each operation starts the bundled CLI through Foundation Process with fixed executable and argument arrays, a minimal environment and bounded JSON output/diagnostics. No shell interprets filenames. One serial batch reports real worker stages and result paths, with cancellation forwarded to its child. No webview or codec is resident in the idle shell. The macOS build script packages the worker, optimized brand derivatives and license notices into a locally signed development bundle.

Automated checks cover action availability, radial geometry and cancellation before process launch. A native button-to-worker conversion has been tested on Apple silicon. Finder gestures, protected-folder chooser access, VoiceOver, multiple displays/Spaces and signed distribution require further interactive validation. Compilation and geometry tests do not establish that integration evidence.

The experimental Shift gesture installs a mouse observer only after opt-in.
Disabling it removes observation and its polling timer; ordinary startup does
not access the drag pasteboard for this feature. Failed observer registration
leaves the gesture disabled and the file chooser remains available.

## Studio workspace

`apps/studio` compiles Svelte/TypeScript assets into a separate Tauri 2 process, opened on demand by the menu-bar host. It exits when its window closes. The embedded macOS bundle shares the outer app’s worker; standalone Studio uses a sibling worker. Engine paths come from the bundle layout, never renderer input, shell lookup or an environment override.

The native chooser issues opaque selection tokens. Renderer commands accept tokens and typed image options; input paths are omitted from serialized selections. The capability list allows only workspace commands and native theme selection, with no general filesystem or shell API. A restrictive content policy disallows remote content. Previews convert supported 8-bit RGB matrix/TRC ICC profiles to sRGB before orientation and thumbnailing, using relative-colorimetric rendering. Alpha stays unchanged; thumbnails never enlarge the input. LUT profiles and HDR transfer functions are unavailable. Preview conversion changes no saved pixels or profiles. Previews use bounded regular-file reads, profile-table limits and decode limits; one blocking preview owns admission until it finishes. Stale frontend preview requests cannot replace the current selection. Processing uses the same serial worker protocol and per-user admission lock as Wirl.

Studio provides image format, quality, target-byte, resize, rotation and flip controls, per-file batch results, on-demand previews, cancellation and native reveal. A sun/moon toggle saves appearance locally; Use system restores OS appearance. Website and Studio share a 480 ms circular reveal with reduced-motion and unsupported-WebView fallbacks. Studio checks native window focus: active views use the circular reveal; inactive views use a bounded surface fade because their animation clocks may be throttled. Native window chrome follows the selected appearance through Tauri. The About dialog provides the software license and packaged third-party notices. Actual native-webview IPC, output pixels, cancellation and close-during-encoding have been exercised on Apple silicon macOS. Browser mock tests establish UI behavior only. Native chooser permissions, assistive technology, Windows/Linux GUI integration and release packaging need separate acceptance; Linux portal dependencies also need maintenance review before distribution. Other category-specific processing engines remain unimplemented.

Studio’s file utility workspace hashes any regular file through the same worker
and admission lease as image jobs. The chooser issues opaque input tokens;
renderer paths are rejected. SHA-256 uses 64 KiB reads, reports byte progress,
and checks cancellation between reads. Observable size, modification-time and
(on Unix) file-identity changes invalidate the result; this is a best-effort
change check, not a filesystem snapshot. No source or checksum sidecar is written.
Expected hashes are compared locally; a matching hash alone does not establish
that a file is trustworthy.

Studio image drops enter through Tauri’s native root-window drag events. Only a completed drop starts inspection; hovering does not open files. Validation runs away from the UI thread, shares chooser/job admission, and replaces the entire selection only on success. A typed channel returns selection tokens and status, with cancellation retaining the previous selection/results. It adds no general filesystem, shell or event-listening permission. Native event-injection tests verify the channel/workspace/worker route; physical Finder drags and protected-folder consent still need separate runtime acceptance.

Studio accepts `--open FILE...` to select images without starting processing. These native arguments share asynchronous drop inspection, cancellation and atomic selection admission. Invalid command-line Unicode is rejected with an error. Completed images can be compared with their originals using scaled previews, actual pixel dimensions and measured file sizes; unsupported profiles remain unavailable for previews.
