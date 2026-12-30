# Reliability audit after 1.2.0

Started 30 December 2026, on branch `audit/filewirl-complete-reliability`. Nothing here is released.

Severity: Critical loses or exposes data, High stops ordinary work, Medium has a way round it, Low is a detail. Status: Fixed means the change has a test that covers it; anything not yet run in an app says so.

## Issues

| ID | Component | Severity | Systems | Status |
| --- | --- | --- | --- | --- |
| [R1](#r1-the-result-card-is-cut-off) | Wirl | Medium | macOS | Fixed |
| [R2](#r2-small-pictures-refused-as-too-large) | Image engine | High | All | Fixed |
| [R3](#r3-pictures-refused-for-their-colours) | Image engine | High | All | Fixed |
| [R4](#r4-ordinary-svgs-refused) | SVG | High | All | Fixed |
| [R5](#r5-ordinary-gifs-refused) | GIF | High | All | Fixed |
| [R6](#r6-pages-and-frames-left-out-without-a-word) | Results | Medium | All | Fixed |
| [R7](#r7-photos-could-not-be-placed-in-a-pdf) | PDF editor | High | All | Fixed |
| [R8](#r8-damaged-photo-details-stopped-a-conversion) | Metadata | Medium | All | Fixed |
| [R9](#r9-a-waiting-job-gave-up-after-five-minutes) | Worker queue | Medium | All | Fixed |
| [R10](#r10-low-limits-on-counts-and-page-size) | Several | Medium | All | Fixed |
| [R11](#r11-valid-zip-files-called-damaged) | Archives | High | All | Fixed |
| [R12](#r12-excels-separator-line-became-a-row) | Tables | Medium | All | Fixed |
| [R13](#r13-labelled-yaml-refused) | Data | Medium | All | Fixed |
| [R14](#r14-colour-changes-were-slow-on-large-pictures) | Image engine | Low | All | Fixed |
| [R15](#r15-only-the-first-part-of-a-gz-file-was-unpacked) | Archives | Critical | All | Fixed |
| [R16](#r16-xml-with-a-document-type-refused) | Data | Medium | All | Fixed |
| [R17](#r17-the-result-card-could-stay-out-of-view) | Wirl | Medium | macOS | Fixed |

### R1 The result card is cut off

A job that ended within 0.2 seconds left its result at the height of the progress card. The entrance animation was still running and put the old frame back after the card had grown. The card now keeps its resting frame, and the later change wins. Test: the card test in `scripts/test-macos.sh`, which fails on the old code (89 points instead of 105). Seen in the app with a Word to PDF job. A card left outside every display comes back; the test moves it there and sends the system's notice. Not tried with a real second display. Windows and Linux are not affected: their window has one fixed size.

### R2 Small pictures refused as too large

Repro: a 3.19 MB JPEG of 200 megapixels, a 1.73 MB panorama, or a 0.19 MB screenshot of a long page. Each was refused with a size error. The limits were 150 million pixels and 30,000 pixels a side, unrelated to the size of the file and lower than memory requires. They now follow from the memory a picture needs (8 bytes for each pixel, 2 GiB in all), and the message states the picture's size and the limit. Watermarks, turning and overlays counted 12 to 32 bytes for each pixel and refused large pictures the rest of the engine took; they count what they use.

### R3 Pictures refused for their colours

Only plain RGB profiles were accepted. Grey, table-based, CMYK and damaged profiles, PNG gamma and colour codes, HDR, and palette, Lab, CMYK and 16-bit TIFFs were refused, some only for certain output formats. One module, `colour.rs`, now decides what the numbers in a file mean and every tool uses it. The colour library also skips a table profile that lacks the requested intent without an error, which gave wrong colours; the engine tries the other intents. A file is opened by its contents, not its extension.

### R4 Ordinary SVGs refused

A doctype, embedded pictures, repeated names, links, more than 30,000 shapes or deep groups were enough. They are drawn now. Scripts are never run, and external files are still refused.

### R5 Ordinary GIFs refused

More than 200 frames, a frame partly outside the canvas, a missing last byte or unusual settings were enough. The frame limit is what the format's numbering allows, and frames are drawn one at a time.

### R6 Pages and frames left out without a word

Images to PDF, Combine, Split and conversions used only the first page or frame of a file and did not say so, or refused the file. PDF tools wrote notes that Wirl dropped. All of them reach the result now, on every system.

### R7 Photos could not be placed in a PDF

A picture over 8,192 pixels a side, over 30 MB, or in another format than PNG or JPEG was refused. It is read like any other picture, and made to fit when it is longer than a page needs.

### R8 Damaged photo details stopped a conversion

With "keep details" on, damaged or oversized EXIF refused the whole picture. The picture is saved without them and the result says so.

### R9 A waiting job gave up after five minutes

A second job behind a long video failed with "Another job is still running". The lock is freed by the system when its owner ends, and waiting can be cancelled, so the time limit had no use.

### R10 Low limits on counts and page size

| What | Before | Now |
| --- | --- | --- |
| Files in one selection | 1,000 | 10,000 |
| Files in Verify a file | 100 | 10,000 |
| PDFs merged from Wirl | 100 | 1,000 |
| PDF pages saved as pictures at once | 1,000 | 50,000 |
| Pixels in one saved page | 100 million | 200 million |
| Pages read by text recognition | 1,000 | 50,000 |
| Pages rebuilt by redaction | 500 | 5,000 |
| PDF repair | 512 MB, 20,000 pages | 1 GiB, 50,000 pages |
| Size of a new canvas in Studio | 40 million pixels | 268 million |

### R11 Valid ZIP files called damaged

ZIP allows several packing methods, and Filewirl was built with three of them. Windows packs files over 2 GB with Deflate64, so an ordinary archive from Explorer was "damaged or incomplete". Deflate64, LZMA and PPMd are read now. The remaining methods, such as Zstandard, are named in the message. Test: `every_zip_method_is_read_or_named`.

### R12 Excel's separator line became a row

Excel accepts and many programs write `sep=;` as the first line of a CSV. It was read as data and moved the headings to the second row. It now sets the separator.

### R13 Labelled YAML refused

`!Ref name` and similar labels, used by CloudFormation and Home Assistant, stopped every conversion from YAML. The value is kept and the label left out. Format YAML keeps both.

### R14 Colour changes were slow on large pictures

Each pixel worked out powers that depend only on 256 possible values. They are worked out once. On a 108 megapixel photo, greyscale went from 18.5 to 5.3 seconds of processor time and exposure with contrast from 14.1 to 8.7. The files are identical, byte for byte.

### R15 Only the first part of a .gz file was unpacked

A gzip file may hold several parts, one after another, which log rotation and parallel packers write. Filewirl stopped after the first and reported success, so the rest of the text was missing from the new file. The archive itself was never changed. `.tar.gz` had the same fault. All parts are read now, and padding after the last is still ignored. Test: `single_gz_files_decompress_beside_the_archive`.

### R16 XML with a document type refused

Any XML with a `<!DOCTYPE` line, such as an Apple property list, "can't be read". It is read now, and Format XML keeps the line. Files it points to are never opened, and shortcuts that would expand to more than 256 MB or that hide elements are refused. Test: `xml_with_a_document_type_is_read_but_cannot_expand_without_end`.

### R17 The result card could stay out of view

An error stays on screen until it is closed. If its display was unplugged, nothing brought the card back. It now moves to a display that is there. The test puts the card outside every display and sends the system's notice; no real second display was used.

## Limits that stay

These protect memory or stop files made to do harm: 1 GiB for one picture or PDF, 2 GiB of decoded picture, the unpacked size and ratio of archives, nesting depth in archives, SVGs and PDFs, 20 million spreadsheet cells, and the 8 GiB ceiling of the worker process.

## Checks

| Check | What it covers | Result |
| --- | --- | --- |
| `scripts/check-picture-variants.py` | 77 unusual but valid pictures | 1.2.0: 39 of the first 75. Now all 77 on macOS, and all 75 made on Windows and Linux |
| `scripts/check-file-variants.py` | 274 text, table, data, document, archive, PDF, sound and video files, written by other libraries | None failed. Skipped for a missing codec: 3 on macOS, 3 on Windows, 7 on Linux. Most of these pass once FFmpeg is installed |
| `scripts/sweep-all-tools.py --edges` | All 89 tools with odd file names, a second run, a locked folder, damaged input and three files at once | No problems on any system. Windows has no locked folder check |
| Engine and command line tests | | macOS 615, Linux 608, Windows 596 passed. None failed or skipped |
| macOS app tests | Wirl, the result card, gestures, settings | 397 passed |
| Studio tests | | Linux 139, Windows 118 passed. 2 ignored in that run: one needs the files of a published release; the other ran every Wirl action and now runs in Desktop packages and Studio |
| Studio interface | 56 groups of checks in Chromium and WebKit, and every tool screen at four window sizes | All passed |
| `scripts/check-studio.py` on the built macOS app | Studio's own window, preview, tools, cancelling and closing, through the real engine | All passed. A 2.6 MB photo of 168 million pixels converts; 1.2.0 made nothing |
| Wirl drag | Two versions of Windows, and Dolphin, Nautilus, Thunar and PCManFM on Ubuntu 22.04 and 24.04 | All passed |
| Built macOS app | One conversion started through Wirl, five times, with the card's window measured from outside | The card grew to fit each time. The computer was too busy to finish a job within 0.2 seconds, so that moment is covered by the app tests only |

Tools and systems are in the [tool matrix](compatibility-matrix.md).

## Not tested

- A second display, or unplugging one.
- Sleep and wake, and full screen, during a job.
- Real computers with Windows or Linux. Those results come from GitHub's virtual ones.
- Every control by hand. Studio's controls are covered by automated checks.
