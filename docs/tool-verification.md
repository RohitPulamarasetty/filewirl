# Tool verification

An independent audit of all 72 tools in `apps/studio/src/toolRegistry.json`,
done on 13 December 2026 against Filewirl 0.7.0 plus the fixes listed below.
It says what was checked, by what, on which platform, and what was not.

Each setting of each tool was then checked on its own, with the default and a
different value, in [tool settings verification](tool-settings-verification.md);
the statuses below were updated from it on 14 December 2026.

## 0.9.0, 23 December 2026

On macOS (Apple silicon), with the engine of the packaged 0.9.0 candidate:
`scripts/sweep-all-tools.py` passed 89 of 89 tools with 78 of 78 damaged inputs
handled, `scripts/test-tool-matrix.py` 292 passed and 0 failed (21 formats have
no fixture there), and `scripts/test-installed-app.py` 13 of 13. What was pressed
and changed in the window is in [everyday readiness](everyday-readiness.md).

A shorter session used real mouse and keyboard events on the Mac desktop, in a test
copy of Studio with its own identity and data. It covered the native file chooser,
folders dragged from Finder, Open With from Finder, Show in Finder, search, both
themes, resizing, a restart that kept theme, history and window place, reading text
from a PDF and a PNG, drawing and undoing marks in Sign, and playing, trimming and
saving a video whose length PyAV confirmed. It used 3 of the 89 tools. It found the
list, notice, preview and window faults that the changelog names.

Wirl was checked the same day in a test copy built from the candidate with its own
identity, by pressing its controls through macOS accessibility, not with a mouse.
On a photo: WebP, Rotate, Resize, Make PDF, Show in Finder and More tools. On a PDF:
To images, and Sign, which opened that tool in Studio with the file. Sizes and pages
were read with `sips` and pypdf, and the originals were unchanged. Files were given
to Wirl directly, so the drag gesture, Finder's quick action, the shortcut and Wirl's
other actions were not part of it.

Not done: that session with the other tools, with system notifications, or with the
installed package; the Intel half of the Mac app, which is present but was not run;
and any use on a physical Windows or Linux desktop. Reading text in scans uses a different
recogniser on each system, so its accuracy differs between them.

The rest of this page is the audit of 13 December, as it was written.

## How to read the statuses

- **Verified** means the tool ran on valid input, refused damaged and empty input
  without leaving output or staging files, left the originals unchanged, and its
  output was read back by a tool that is not Filewirl's own code (Pillow, pypdf,
  openpyxl, PyAV, `zipfile`, `tarfile`, `py7zr`, `wave`, `hashlib`) for at least
  one setting. It does not mean every setting was measured; the notes say which
  were.
- **Partial** means the tool ran and passed those checks, but some of what it
  promises was not measured independently, or the path was only exercised on part
  of its formats.
- **CI** in the Windows and Linux columns means: `scripts/sweep-all-tools.py`
  passed 72 of 72 tools, with 61 of 61 damaged-input checks and originals
  unchanged, on Windows x64 (installed NSIS app) and Linux x64 (installed deb) in
  the Desktop packages workflow, run 49067858808 on commit 8b36fb8, together with
  `scripts/test-installed-app.py` (also the AppImage and a Fedora rpm) and
  `cargo test --workspace` on Ubuntu, Windows and macOS in the Core workflow.
  That run used the open-formats media engine, so the media tools were exercised
  with WebM, MKV, Opus, MP3, FLAC and WAV, not MP4 or M4A. Nobody has used these
  platforms on a physical desktop, and this audit did not re-run CI for them.
  Run 49067858808 predates the fixes below; CI on this pull request covers them.
- There is no "not verified" tool, but several paths inside tools are not
  verified; they are listed under Known limits and in the notes.

macOS here is a real Mac (macOS 27.2.1, arm64): the release `filewirl` binary
built with `cargo build --release`, and `filewirl-media` built locally with
`scripts/build-media-engine.sh` (open profile: FFmpeg 8.1.4, LAME, Opus, libvpx;
the six media tools could therefore be verified, not skipped). Studio's
interface (the Svelte app and native shell) was not exercised in this audit; its
browser contract scripts run in the Studio workflow on macOS.

## Matrix

| Tool | Group | macOS (verified locally) | Windows and Linux | What was checked, and limits |
| --- | --- | --- | --- | --- |
| `convert` | images | Verified | CI | Pillow reads sizes, alpha, EXIF/GPS (stripped by default, kept per `keep-*` option for JPEG/PNG/WebP/TIFF). JPEG, PNG, WebP, TIFF, BMP, GIF written; AVIF, JPEG XL and HEIC outputs were written but not decoded by an independent tool. Limits: 8-bit only (16-bit PNG is refused with a message), WebP is lossless unless `--webp-lossy`, AVIF/HEIC/JPEG XL cannot retain EXIF, ICO up to 256 px, GIF alpha needs a policy, 30,000 px per side and 150 MP. |
| `compress` | images | Verified | CI | JPEG size falls with quality (q90 172 KB, q50 70 KB from a 179 KB q92 source); lossy WebP gave smaller files at lower PSNR than JPEG at the same setting. Default JPEG quality is below the source's, so output can be smaller and visibly different. |
| `resize` | images | Verified | CI | Dimensions, percent and fit checked. Enlarging is ignored unless `allow-upscale` is set (Studio exposes it); `width` above the source size silently keeps the source size otherwise. |
| `crop` | images | Verified | CI | Output size equals the box; EXIF orientation is applied before cropping. |
| `rotate` | images | Verified | CI | 90 degrees swaps width and height; EXIF orientation 6 is applied on conversion. |
| `adjust` | images | Verified | CI | Grayscale checked pixel by pixel; exposure (mean 81, 112, 151 of 255 for -1, 0, +1 EV), contrast (standard deviation 12, 25, 32) and saturation (0, 131, 196) measured with Pillow in both directions; an exposure of 6 EV is refused. |
| `enhance` | images | Verified | CI | Sharpen raises (25 to 54) and denoise lowers (25 to 11) the standard deviation of a noisy test image; auto-levels stretches a 90-153 range to 0-255. 8-bit sRGB only. |
| `watermark` | images | Verified | CI | Text size, opacity, anchor, margin and colour, and the image watermark's width, opacity, anchor and margin, measured from the bounding box and pixels of what changed. |
| `canvas` | images | Verified | CI | Canvas size checked; smaller canvases clip edges by design. |
| `metadata` | images | Verified | CI | Fields read from a JPEG with GPS, camera and artist tags; selective retention checked per format. Removal happens by saving a copy. |
| `redact` | images | Verified | CI | Fill colour, several boxes, and pixelate and blur at two strengths measured with Pillow; pixels outside the box are unchanged. |
| `palette` | images | Partial | CI | Prints a colour list for a test image; values not compared against an independent quantiser. |
| `icons` | images | Verified | CI | ICO written at the requested size and read back by Pillow. |
| `combine` | images | Verified | CI | Row layout size checked; the sweep also checks that the command takes an output folder. |
| `split` | images | Partial | CI | Tile count checked (at least two); pixel-exact tiles are covered by Rust tests. |
| `images-pdf` | images | Verified | CI | pypdf reads one page per image. |
| `animation` | images | Verified | CI | GIF frames extracted: 2 of 2. |
| `pdf-organize` | pdf | Verified | CI | pypdf: page order `3,1` starts with page 3's text. A backwards range such as `3-1` is refused (now with a clear message). |
| `pdf-merge` | pdf | Verified | CI | pypdf: 3 + 1 pages = 4; the first file's title and author are kept. |
| `pdf-split` | pdf | Verified | CI | One PDF per page (3 of 3 for a 3-page file). |
| `pdf-images` | pdf | Verified | CI | PNG per page at the chosen resolution (50 dpi 208x277; 600 dpi 6400x4800); above 600 dpi is refused, a page that would exceed the pixel limit is refused with its size. |
| `pdf-extract` | pdf | Verified | CI | pypdf: page 2 only; duplicates and out-of-order pages are allowed; page 0 and out-of-range refused. |
| `pdf-rotate` | pdf | Verified | CI | pypdf: rotation 90 on the chosen page only. |
| `pdf-compress` | pdf | Verified | CI | `--no-compress` is now refused (it was accepted and ignored). Default is lossless repacking (6 photo pages 2.99 MB to 2.99 MB, so it often saves almost nothing). Picture levels: high 1.82 MB, balanced 1.34 MB, small 0.82 MB (pictures capped at 1400 px). Encrypted input without a password is refused. |
| `pdf-properties` | pdf | Verified | CI | pypdf reads the new title. |
| `pdf-protect` | pdf | Verified | CI | pypdf: encrypted; print, copy and edit rights follow their switches (`--allow-edit` is new); round trip with `pdf-unlock`; wrong password refused with no output. |
| `pdf-number` | pdf | Verified | CI | Format, start number and skip-first read back by pypdf ("Page 7 of 8"); position, size and colour measured in a render. `{total}` is the last number given, not the page count. |
| `pdf-watermark` | pdf | Verified | CI | Page text read back by pypdf; pages, opacity, size, straight or diagonal, position and colour measured in a render. |
| `pdf-text` | documents | Verified | CI | TXT, Markdown and JSON with a page range checked against known text. Scanned PDFs have no text and are not OCRed. |
| `pdf-crop` | documents | Verified | CI | pypdf: crop box narrower than the media box on the chosen page only; margins that leave nothing are refused. |
| `pdf-unlock` | pdf | Verified | CI | Needs the password; it does not break passwords. |
| `document-convert` | documents | Verified | CI | Word to text and PDF checked; deeply nested HTML, Markdown and RTF (100,000 levels) convert without crashing. A 50 MB single-line text now converts in 4 s (it used to take minutes and over a gigabyte). Complex Word layout is simplified. |
| `document-merge` | documents | Verified | CI | Word plus Markdown into one PDF (pypdf reads it). |
| `ebook-convert` | documents | Verified | CI | EPUB text found in the TXT output; a package path that escapes the archive is refused. |
| `office-media` | documents | Verified | CI | Picture extracted from a DOCX; `scripts/test-settings.py` confirms pictures come out unchanged. An 800 MB XML part is refused as too large. |
| `sheet-convert` | spreadsheets | Verified | CI | openpyxl reads the XLSX. CSV text stays text (leading zeros, formulas such as `=SUM()`, large integers are kept as strings, not turned into formulas), but a plain date such as 2024-01-01 becomes a date cell in XLSX. More than 16,384 columns or a 32,767-character cell is refused for XLSX with a message. A sparse sheet with a cell at XFD1048576 is refused instead of allocating memory. |
| `sheet-merge` | spreadsheets | Verified | CI | Two CSV files become two sheets (openpyxl). |
| `sheet-edit` | spreadsheets | Verified | CI | Edited table saved as CSV in the sweep; that values stay exactly as written is covered by the Rust tests and the settings script, not re-measured here. |
| `csv-merge` | spreadsheets | Verified | CI | Columns matched by header. |
| `csv-split` | spreadsheets | Verified | CI | Parts keep the header; a 30 MB single cell splits without trouble. |
| `csv-clean` | spreadsheets | Verified | CI | Trim, drop empty and dedupe give the expected rows; ragged rows are left as written. |
| `slides-convert` | presentations | Verified | CI | ODP slide text found; notes option. |
| `data-convert` | data | Verified | CI | `delimiter` and `header` now apply to CSV and TSV (they were ignored). JSON to YAML, XML, CSV, XLSX checked; big integers and Unicode survive. TOML cannot hold integers above 9.2 quintillion or null: nulls are dropped with a notice and a too-large integer is now refused with a clear message. XML nested more than 400 levels is refused (it used to abort the process). External entities and entity bombs are refused. |
| `data-format` | data | Verified | CI | JSON pretty-print parses back; very deep nesting is refused, not crashed. |
| `text-encoding` | data | Verified | CI | windows-1252, Shift_JIS and UTF-16 converted to UTF-8; BOM removed; automatic detection chose windows-1252 for a Latin file. |
| `base64` | data | Verified | CI | Round trip of a 20 KB random file is byte-exact; invalid Base64 refused with nothing written. |
| `archive-create` | archives | Verified | CI | ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2 and TAR.XZ read back by zipfile, py7zr and tarfile: names with accents and spaces, empty folders and the executable bit kept; symlinks skipped; a ZIP password uses AES; a 7Z password also hides names. Two same-named files from different folders become `same.txt` and `same (2).txt`. |
| `archive-extract` | archives | Verified | CI | Path traversal (`../`, absolute, drive letters), symlinks and link-through writes cannot escape the output folder; skipped entries are reported; a 3 GB zero-filled ZIP of 3 MB is refused as a compression bomb; a wrong password writes nothing. |
| `archive-test` | archives | Verified | CI | Reports damage; checks a bomb without extracting it. |
| `archive-convert` | archives | Verified | CI | tar.gz to zip keeps every entry and folder. |
| `audio-convert` | audio | Verified | CI: open engine formats only | PyAV and the `wave` module: gain +6 dB gives peak 15,960 (expected 15,962), normalize reaches -1 dBFS, fades, speed 2x halves the length, trim 1 s, silence shortening, channel count and sample rate changes, MP3 and Opus bitrate respected; invalid values refused. Opus, MP3, FLAC and WAV on every platform; M4A, AAC, ALAC, AIFF and CAF come from macOS here. |
| `audio-merge` | audio | Verified | CI: open engine formats only | Two 4 s files give 8 s; gain and sample rate applied. |
| `audio-split` | audio | Verified | CI: open engine formats only | 1.5 s parts of 4 s give 3 parts (1.5, 1.5, 1.0); segments under 1 s are refused (Studio and CLI agree). |
| `audio-tags` | audio | Verified | CI: open engine formats only | Title written to an MP3 and read back by PyAV. WAV is refused with a message (tags can be edited in MP3, M4A, FLAC, Ogg and Opus). |
| `video-convert` | video | Partial (engine) / Verified (macOS MP4) | CI: open engine formats only | Built `filewirl-media` locally and checked WebM, MKV and GIF: PyAV reads size, frame rate, duration (exact), rotation, crop, aspect crop and pad, mute, trim, bitrate and CRF presets; odd sizes are rounded down to even. macOS saves MP4, MOV and M4V with its own encoder: H.264 plus AAC checked. Limits: on a Mac without FFmpeg, MP4, MOV and M4V take a size preset but no quality, bitrate or target size; the error says so. From 0.8.0, crop, rotate, flip, speed, frame rate, shape, mute and trim all apply, and H.264, HEVC, ProRes and MPEG-4 inputs open through the system's decoders. |
| `video-split` | video | Partial | CI: open engine formats only | WebM split into 1.5 s parts verified (3 parts, exact durations). MP4 output on macOS is refused with the open engine (Studio offers only formats this computer can write). |
| `video-merge` | video | Partial | CI: open engine formats only | WebM join of two clips (8.0 s), clips of different sizes, and a join with `fps` and `mute` verified. A clip with sound joined to one without is refused with advice. MP4 output needs an engine that can write it. |
| `video-gif-edit` | video | Verified | CI: open engine formats only | GIF resized to the requested width. |
| `video-frames` | video | Partial | CI: open engine formats only | WebM to PNG and JPG: one picture, a series at 2 per second (8 frames of 4 s), and a start-to-end range verified. Stops at 3,000 pictures with a notice. MP4/MOV/M4V/3GP/AVI inputs cannot be read by the open engine; a sound file is now reported as having no picture, not as damaged. |
| `video-audio` | video | Verified | CI: open engine formats only | Opus, FLAC and WAV tracks extracted from a WebM and from an H.264 MP4 (M4A through macOS); trim applied; a silent video is refused with a message. |
| `video-mute` | video | Verified | CI: open engine formats only | PyAV: picture stream only, no re-encode of the picture; a video without sound is refused with a message. |
| `checksum` | utilities | Verified | CI | SHA-256 compared with hashlib in the sweep. |
| `file-hashes` | utilities | Verified | CI | SHA-256 line matches hashlib; one unreadable file stops the whole batch with an access message. |
| `hash-verify` | utilities | Verified | CI | OK, DIFFERENT and MISSING each reported correctly. |
| `duplicates` | utilities | Verified | CI | Identical copies listed; directories must be expanded by the caller (Studio does). |
| `file-compare` | utilities | Verified | CI | Identical and different files, with a text difference. |
| `batch-rename` | utilities | Verified | CI | Collisions, path separators, `..`, reserved names (CON), empty patterns refused; an in-place rename onto an existing file is refused and nothing changes; preview writes nothing. |
| `file-report` | utilities | Verified | CI | JSON parses; one unreadable file stops the batch with an access message. |
| `file-split` | utilities | Verified | CI | Parts are 1 KB or more; writes a `.sha256` manifest. |
| `qr-create` | utilities | Verified | CI | PNG and SVG; text above 2,900 bytes refused; Unicode text round-trips through `qr-read`; error-correction levels accepted. |
| `qr-read` | utilities | Verified | CI | Reads back the code the tool created, including accents, CJK and emoji. Reading real camera photos was not tested. |
| `file-join` | utilities | Verified | CI | Parts joined in any order; a missing part is named; a damaged part is caught by the manifest. |

## What was run

On the local macOS machine, with the open-profile engine beside the binary:

| Check | Result |
| --- | --- |
| `cargo fmt`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace --locked` (with `FILEWIRL_MEDIA_ENGINE` set so the engine tests run) | pass |
| `scripts/sweep-all-tools.py` (`FILEWIRL_MEDIA_PROFILE=open`) | 72 of 72 tools; 61 of 61 damaged inputs handled; originals unchanged |
| `scripts/test-tool-matrix.py` | 209 passed, 0 failed, 14 without a fixture (XLS/XLSB, hash lists, HEIC QR); open-engine video limits print as LIMIT |
| `scripts/test-settings-matrix.py` | every setting of every tool, default against a tested value, read back by an independent library, plus invalid values, odd paths, batches, no clobbering, originals, progress and damaged input; see [tool settings verification](tool-settings-verification.md) |
| `scripts/test-settings.py` | 51 of 51 setting checks passed |
| `scripts/test-tool-limits.py` | 78 large-input cases, 0 problems: every cancelled job stopped (under 3 s) and left nothing behind |
| 684 corrupted copies (truncated, bit-flipped, wrong header, empty) fed to 36 tool invocations covering images, PDF, Office, data, archives, audio and video | no crash, no hang, no partial or empty output, no staging file left |
| Hostile inputs: zip and tar path traversal, link-through writes, a zip bomb, 100,000-pixel and zero-size images, GIF with 65,535 square canvas, nesting 100,000 deep in JSON, YAML, TOML, HTML, Markdown and RTF, XML entity bombs and external entities, a sparse XLSX | all refused or handled without crash, except the two defects fixed below |
| Settings of the six media tools against PyAV | see the matrix |

The sweep checks one representative setting per tool. `scripts/test-settings.py`
and the Rust tests cover more of them, and this audit measured the media settings
(trim, gain, normalize, fades, speed, silence, channels, sample rate, bitrate,
resolution, fps, rotate, flip, crop, aspect, mute) directly.

## Defects found and fixed

| Tool | Problem | Fix and test |
| --- | --- | --- |
| Every tool that reads XML (data tools, Office and OpenDocument files, EPUB) | An XML file nested about 20,000 levels deep overflowed the stack and aborted the whole process (in Studio, the worker). | XML deeper than 400 levels is now refused with a message before parsing. Test: `xml_nested_far_deeper_than_real_files_is_refused_not_a_stack_overflow`. |
| `document-convert`, `document-merge`, `ebook-convert`, `slides-convert`, `sheet-convert` to PDF | A long run of text with no spaces (a 2 MB line) took 293 s and 1.2 GB and then failed; 50 MB took 164 s and 1.9 GB. The word-breaking was quadratic. | Wrapping consumes the word from the front: the same 2 MB takes 0.15 s, 50 MB takes 4 s. Test: `one_enormous_word_wraps_in_linear_time_and_keeps_every_letter` (keeps every letter, bounded time). |
| `data-convert`, `pdf-compress`, file-tool batches | Found by the per-setting audit: `delimiter` and `header` ignored for CSV, `--no-compress` ignored by `pdf compress`, missing per-file progress, a misleading missing-output-folder message. | See the defect table in [tool settings verification](tool-settings-verification.md). |
| `video-convert`, `video-frames` | A sound file given to a video tool was reported as "damaged". | It now says the file has no picture and points to the audio tools. Test: `a_sound_file_given_to_a_video_tool_is_not_called_damaged` (runs with the engine). |
| `video-convert` on macOS | With the engine installed but unable to write MP4, settings such as mute or rotate were refused with "need Filewirl's media engine", which is untrue. | The message now says macOS saves MP4, MOV and M4V with its own engine, which cannot apply those settings, and suggests WebM or MKV. Test: `video_settings_the_mac_cannot_apply_to_mp4_are_not_blamed_on_a_missing_engine`. |
| `data-convert` to TOML | An integer above 9.2 quintillion produced "The completed output failed validation." | It now says TOML cannot hold it and that JSON, YAML or XML can. Test: `a_whole_number_toml_cannot_hold_is_named_not_called_a_failed_validation`. |
| `pdf-organize`, `pdf-extract` | A backwards range such as `3-1` said the page "is outside its PDF". | It now says a range runs from the lower page to the higher one. Test extended: `invalid_requests_are_refused_before_writing`. |

Nothing was removed, disabled or reduced, and no limit was lowered.

## Known limits

These are real and stay, either by design or because they need a decision.

- **Phone video depends on the computer.** A release carries only the
  open-formats engine, which has no H.264, HEVC, AAC or MPEG-4. From 0.8.0 every
  video tool opens them through macOS or Windows (HEVC on Windows needs
  Microsoft's HEVC Video Extensions), and on Linux through an FFmpeg the person
  installed. DivX-style MPEG-4 in AVI is opened by neither macOS nor Windows, so
  it needs an installed FFmpeg everywhere; `scripts/test-tool-matrix.py` reports
  it as LIMIT. Version 0.7.0 opens phone video only in Convert video, Mute video
  and Extract audio, on a Mac.
- **No quality, bitrate or target size on macOS MP4 output** without an installed
  FFmpeg: Apple's converter takes only a size preset.
- **HDR video is not tone-mapped.** It is converted to 8-bit as it is, so it can
  look flatter than on the phone.
- **Odd video sizes** are rounded down to even for WebM (321x181 becomes
  320x180), as the codec requires.
- **Mono sources joined with `video-merge` become stereo.**
- **Picture depth.** Input deeper than 8 bits per channel is refused for PNG
  output rather than reduced; JPEG, WebP, AVIF and HEIC accept it as 8 bits.
- **Image enlargement** needs `allow-upscale`; CLI `--width` larger than the
  source otherwise returns the original size without a message.
- **WebP is lossless by default**, so `--quality` needs `--webp-lossy`.
- **HEIC and HEIF input** uses the system's codec: macOS has one, Windows needs
  Microsoft's HEIF and HEVC extensions, and Linux needs libheif with its HEVC plugin.
- **M4A and AAC** are saved by the system's encoder on macOS and Windows, and by
  an installed FFmpeg on Linux. ALAC, AIFF and CAF are saved on every system.
- **Batches that read every file** (`file-hashes`, `file-report`) stop on the
  first unreadable file instead of skipping it.
- **Very large text to PDF** uses about 35 times the file size in memory
  (25 MB of text took 26 s and 0.9 GB).
- **Cancellation** is prompt for almost everything; converting a very large text
  to PDF stopped about 6 s after the request in one run.
- **XLSX output** turns a plain date such as 2024-01-01 into a date cell; CSV and
  JSON output keep the text. Excel's own limits (16,384 columns, 32,767 characters
  a cell) are refused with a message.
- **Peak memory** from `scripts/test-tool-limits.py` on a Mac, for its large test
  inputs: 2.1 GB for `video-merge` and for `convert` to JPEG XL, 1.9 GB for
  `convert` to AVIF, about 1 GB for several other image tools.
- **Not measured independently:** AVIF, JPEG XL
  and HEIC outputs were written but not decoded by a second decoder; ICC-profile
  conversion (`colour-policy`); `qr-read`
  was not tried on camera photos; Studio's windows, menus, drag and drop,
  notifications and tray on any platform.

## Reproducing

```sh
cargo build --release
scripts/build-media-engine.sh "$PWD/build/media-engine"   # about 20 minutes
mkdir stage && cp target/release/filewirl build/media-engine/filewirl-media stage/
python3 -m venv venv && venv/bin/pip install Pillow pypdf python-docx python-pptx openpyxl av psutil py7zr cryptography
FILEWIRL_MEDIA_PROFILE=open venv/bin/python scripts/sweep-all-tools.py --engine stage/filewirl
```

A release build looks for `filewirl-media` beside the program; only debug builds
read `FILEWIRL_MEDIA_ENGINE`.
