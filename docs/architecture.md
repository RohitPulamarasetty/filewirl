# Architecture

<p align="center"><img src="../assets/architecture-flow.svg" width="760" alt="Studio or Wirl passes the work to the processing engine, which writes new files"></p>

Filewirl is one processing engine with several front ends.

| Path | What it is |
| --- | --- |
| `crates/core` | The engine: every format, edit and tool. No UI and no network code. |
| `crates/cli` | The `filewirl` command, and the worker process the apps talk to. |
| `apps/studio` | Studio. Svelte and TypeScript in a Tauri 2 window, with a Rust host in `src-tauri`. Also draws Wirl on Windows and Linux. |
| `apps/macos` | The macOS menu bar app and its Wirl, in Swift and AppKit. |
| `scripts` | Builds, packaging, release tooling and the larger test suites. |
| `website` | The static site at filewirl.app. |

## Jobs run in a worker

Files are written by a worker, not by the apps. The app starts `filewirl worker` and sends one JSON request on standard input. The worker writes progress and results as JSON lines on standard output, then exits. A decoder that crashes on a damaged file takes down one worker, not the window. Studio does draw some previews itself, using decoders written in Rust.

The request names an operation and its options as typed values. Unknown fields are rejected, and options are validated again in the core. There is no way to pass a shell command or a URL.

A per-user lock decides how many jobs run at once, so Studio and Wirl don't compete for the machine. The limit depends on memory and the performance setting (`resources.rs`).

Cancelling is cooperative. The worker checks between stages, between blocks and between encoder attempts, removes its temporary files and reports that it stopped. Some codec calls have to finish first.

A tool that makes one result per file runs them one by one. A file that fails is listed with its reason and the rest go on. The job itself fails only when nothing could be made. If it is stopped half way, it reports the results already saved (`run_batch` in `crates/core/src/files/mod.rs`).

## Writing a file

Every tool ends the same way:

1. Encode into a private temporary file next to the destination.
2. Read the result back and check it. Images are decoded, PDFs are reopened, archives are listed, media is probed for tracks and duration.
3. Check that the input did not change in the meantime.
4. Rename into place without replacing anything. If the name is taken, try `photo-1.webp`, `photo-2.webp` and so on.

Tools that produce several files build a hidden folder first and publish it in one step. If anything fails or is cancelled, nothing is left behind. A batch is not one transaction: each file succeeds or fails on its own.

## Images

All still images go through one pipeline: decode, apply orientation, redact, crop, resize, rotate, adjust colour, add canvas and borders, watermark, encode.

- Formats are detected from content, not from the file name.
- Resizing works on premultiplied colour in linear light, so edges don't darken and transparent pixels don't bleed.
- An embedded RGB colour profile is kept when the target can store it and converted to sRGB when it can't. HDR transfer functions and CMYK are refused rather than guessed.
- Metadata is dropped unless you choose what to keep. Kept EXIF is rebuilt from a known list of fields, so embedded thumbnails and maker notes never survive.
- Compressing to a size measures the complete encoded file at each quality it tries.
- SVG is rasterised with resvg. Scripts, external references and system fonts are off.
- AVIF and HEIC are only decoded in the worker, because their decoders are C code or belong to the system.

Previews are scaled copies. The saved file is always made from the original.

## PDFs

`lopdf` reads and writes PDF structure and `hayro` draws pages. Merging, splitting and reordering carry over bookmarks, form fields, tags and internal links where they still point at something. What can't be carried over is reported.

Redaction replaces each marked page with a picture of it, so the text underneath is gone and not only covered. Password protection uses AES-256.

Reading text in scans asks the system for the words: Vision on macOS, Windows.Media.Ocr on Windows, and Tesseract on Linux, where the packages carry an English one (`filewirl-ocr`) and an installed one comes first. The words are added as an invisible layer over the page.

## Documents, sheets and data

Each document reader produces one structured model (headings, paragraphs, lists, tables, pictures) and each writer consumes it, so any input can reach any output. The price is that exact layout is not reproduced.

Spreadsheet values keep their types. Numbers that would lose something, such as leading zeros or more than 15 digits, stay text. Data formats go through ordered values so keys keep their order, and every output is parsed again before it is saved.

## Audio and video

Sound is decoded in Rust (symphonia), processed in blocks and written as WAV or FLAC directly. Other formats use `filewirl-media`, a small LGPL build of FFmpeg that runs as a separate program and can be replaced. It has no H.264, HEVC or AAC code. Those go through the system, or through an FFmpeg you installed. [Media formats](media-formats.md) has the details.

## Studio

The web view never sees a file path. Choosing or dropping files gives it opaque ids, and the host resolves them. It has no file system, shell or network permission, and its content security policy allows no remote content.

Tools are described in `crates/core` and exported to `apps/studio/src/toolRegistry.json` by `scripts/sync-tool-registry.py`. Search, the catalogue and the file filters all read that file. There are four kinds of workspace (images, PDF, files and the page editor), and a tool plugs its settings into one of them.

History, settings and the window position are stored in the app's data folder.

## Wirl

Wirl shows up to six positions. The last is always More tools, which opens Studio with the same files. The rest depend on what was selected and what this computer can encode. The rules are in `crates/core/src/wirl.rs`, and in Swift for the macOS app.

On macOS the menu bar app hands files to Studio with an ordinary open-documents event, plus a short note naming the tool. On Windows and Linux a second launch passes its files to the running app. [Platforms](platforms.md) lists the entry points on each system.
