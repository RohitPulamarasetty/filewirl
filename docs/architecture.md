# Processing architecture

The implemented processing layer has two components:

- `crates/core`: typed operation options, image inspection/transforms, bounded decoding/encoding, streaming checksums and output transactions. It has no UI, network client or shell execution.
- `crates/cli`: the `filewirl` command and a versioned JSON worker interface. Desktop entry points can start short-lived workers instead of loading codecs into an idle UI process.

`filewirl capabilities` reports the implemented routes. Current image support is static JPEG, PNG and WebP; WebP encoding is lossless. JPEG supports quality and target-byte compression. Resize keeps proportions, normalizes supported orientation metadata and uses alpha-aware linear-light resampling. Rotation and flips share the same pipeline. Outputs omit EXIF/XMP and preserve supported RGB ICC profiles.

Animation, multipage inputs, 16-bit/HDR images, non-RGB profiles and colour-managed resizing of profiled inputs are rejected. These limitations are explicit errors, not silent flattening or profile removal. File extensions are checked against detected content. Default source and encoded-output limits are 128 MiB, decoded allocation is capped at 256 MiB, dimensions at 16,384 pixels per side and 40 megapixels total. Transform buffers have an additional bound. These checks are not an OS sandbox.

## Output transaction

Read the original → decode/transform → encode with byte bounds → decode and validate format/dimensions → check source changes → write a private temporary file beside the destination → sync → commit without clobbering existing paths.

A collision retries with a numbered name such as `photo-1.webp`. Existing originals, outputs, directories and symlinks are never overwritten. Temporary output cleanup belongs to its owning handle. Each file in a batch has an independent result; the batch is not a multi-file atomic transaction.

Target-size JPEG search keeps a measured candidate under the requested limit. Reducing dimensions requires an explicit option. A final byte count and decode precede commitment; impossible limits fail without a completed output.

## Workers and cancellation

`filewirl worker` accepts one typed protocol-1 JSON request on stdin, bounded to 64 KiB. It emits newline-delimited stage and completion/failure events on stdout. Unknown fields and protocol versions are rejected. Options are validated again in the core. There are no arbitrary engine commands or remote URLs in this protocol.

The CLI uses a private per-user OS file lock to admit one processing job across parent interfaces. Waiting jobs can cancel; the OS releases the lock on process exit. Input paths and content are not written into the lock. Ctrl-C/SIGTERM request cooperative cancellation; the pipeline checks between stages and encoder attempts. An individual codec call may finish before noticing cancellation. Completion is reported only after commit; a cancellation arriving after that point does not undo a valid result.

Native adapters, Studio, optional engines and release installers are separate components and must be documented here when implemented. Compilation alone does not establish native platform support.
