# Reliability audit after 1.2.0

Started 30 December 2026, on branch `audit/filewirl-complete-reliability`. The fixes are for 1.3.0.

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
| [R18](#r18-fixed-size-limits-ignored-the-computers-memory) | Several | High | All | Fixed |
| [R19](#r19-a-hidden-limit-in-the-image-library) | Several | High | All | Fixed |
| [R20](#r20-prophoto-and-other-plain-gamma-profiles-ignored) | Image engine | High | All | Fixed |
| [R21](#r21-kinds-of-tiff-read-wrongly-or-not-at-all) | Image engine | High | All | Fixed |
| [R22](#r22-jpgs-that-no-program-opens) | Image engine | High | All | Fixed |
| [R23](#r23-archives-over-64-gb-refused) | Archives | High | All | Fixed |
| [R24](#r24-pictures-in-documents-lost-their-colour-profile) | Documents | Medium | All | Fixed |
| [R25](#r25-compressing-to-a-size-took-fifty-attempts) | Image engine | Low | All | Fixed |
| [R26](#r26-a-large-picture-could-not-become-an-icon) | Image engine | Low | All | Fixed |
| [R27](#r27-a-slow-first-paint-was-reported-as-a-lost-file) | Tests | Low | Linux | Fixed |
| [R28](#r28-text-in-indian-scripts-and-arabic-fell-apart) | Core, CLI | High | All | Fixed |
| [R29](#r29-parts-of-office-files-left-out-without-a-word) | Documents, sheets | High | All | Fixed |
| [R30](#r30-old-avi-films-called-damaged-on-a-mac) | Video | Medium | macOS | Fixed |
| [R31](#r31-videos-changed-colour) | Video | High | All | Fixed |
| [R32](#r32-a-sound-video-called-damaged-or-never-finished-on-a-mac) | Video | High | macOS | Fixed |
| [R33](#r33-escape-did-not-close-wirls-result) | Wirl | Low | Windows | Fixed |
| [R34](#r34-a-waiting-job-could-be-overtaken) | Engine | Medium | All | Fixed |
| [R35](#r35-pull-requests-tested-another-media-engine) | Tests | Low | Linux | Fixed |
| [R36](#r36-videos-too-bright-on-intel-macs-and-motion-jpeg-shifted) | Video | High | macOS | Fixed |
| [R37](#r37-changing-speed-failed-with-an-older-ffmpeg) | Video | Medium | Linux | Fixed |

### R1 The result card is cut off

A job that ended within 0.2 seconds left its result at the height of the progress card. The entrance animation was still running and put the old frame back after the card had grown. The card now keeps its resting frame, and the later change wins. Test: the card test in `scripts/test-macos.sh`, which fails on the old code (89 points instead of 105). Seen in the app with a Word to PDF job. A card left outside every display comes back; the test moves it there and sends the system's notice. Not tried with a real second display. Windows and Linux are not affected: their window has one fixed size.

### R2 Small pictures refused as too large

Repro: a 3.19 MB JPEG of 200 megapixels, a 1.73 MB panorama, or a 0.19 MB screenshot of a long page. Each was refused with a size error. The limits were 150 million pixels and 30,000 pixels a side, unrelated to the size of the file and lower than memory requires. They now follow from the memory a picture needs (8 bytes for each pixel; see R18), and the message states the picture's size and the limit. Watermarks, turning and overlays counted 12 to 32 bytes for each pixel and refused large pictures the rest of the engine took; they count what they use.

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
| Size of a new canvas in Studio | 40 million pixels | The limit in R18 |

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

### R18 Fixed size limits ignored the computer's memory

R2 raised the limits, but to one number for every computer. A picture may now use half of the computer's memory, at least 2 GiB and at most 16. PDFs and files that have to be held whole follow the same number. Resizing also refused a picture exactly at the limit; it doesn't now.

| Memory | Pixels in one picture | Picture file | PDF |
| --- | --- | --- | --- |
| 4 GB or less | 268 million | 2 GB | 1 GB |
| 8 GB | 536 million | 4 GB | 2 GB |
| 16 GB | 1,073 million | 4 GB | 4 GB |
| 32 GB or more | 2,147 million | 4 GB | 4 GB |

`filewirl resources` prints the numbers for the computer it runs on.

### R19 A hidden limit in the image library

The library's shortcut for reading a picture refuses anything over 512 MiB, about 178 million pixels. Eight places used it: Images to PDF, saving PDF pages as pictures, splitting, GIF frames, video frames, documents and two kinds of picture inside PDFs. They use Filewirl's limit now, and `pictures_are_never_read_with_the_librarys_own_limit` fails if the shortcut comes back.

### R20 ProPhoto and other plain gamma profiles ignored

A profile can give its curve as one number. The colour library returns a very large negative value for black when that number is under 2.2, so the profile looked broken and the picture was read as sRGB: visibly dull and too dark. ProPhoto (1.8) is the common case. The curve is now written as a formula, which gives the exact result. Compared with LittleCMS and with the arithmetic itself. Test: `a_profile_with_one_gamma_number_is_used`.

### R21 Kinds of TIFF read wrongly or not at all

BigTIFF files were refused. Transparency beside print or Lab colours was dropped. Colours stored multiplied by their transparency came out too dark. A spare ink is left out and the result says so. TIFFs that Filewirl writes now state that their fourth channel is transparency; some programs ignored it. Tests: the four in `tiff_in.rs`.

### R22 JPGs that no program opens

The format allows 65,535 pixels a side, but the library nearly every program uses stops at 65,500. Filewirl wrote longer ones without a word. It now names the limit and what to save instead. WebP's 16,383 is named the same way.

### R23 Archives over 64 GB refused

Packing or unpacking stopped at 64 GB, even for the user's own files. There is no limit on packing now. An archive may unpack to 64 GB or to 1,000 times its own size, whichever is more, which stops only files made to fill a disk.

### R24 Pictures in documents lost their colour profile

A Word, HTML or Markdown file saved as PDF kept the picture and dropped its profile, so photos from recent phones looked dull. The profile goes along now. Test: `pictures_keep_the_colours_their_profile_gives_them`.

### R25 Compressing to a size took fifty attempts

Each quality was tried in turn from the top. The range is halved now, at most eight attempts for one picture size.

### R26 A large picture could not become an icon

Without chosen sizes, a picture over 256 pixels was refused by the command line. It now gives the four sizes Windows asks for: 16, 32, 48 and 256.

### R27 A slow first paint was reported as a lost file

The GitHub check "Tool screens (normal)" failed on `c3871a3` with "dropped files do not appear" for Crop PDF. In about 200 timed drops on the same system the file was in the page within 212 ms each time. WebKit on Linux then sometimes blocked the page for over 2 seconds to paint, and the test's question from outside the page timed out. The time is measured inside the page now, with the same 2-second limit, and a drop that really is lost still fails.

### R28 Text in Indian scripts and Arabic fell apart

Repro: a document with a line of Telugu saved as PDF, `DRAFT తెలుగు` as a PDF watermark, or the same in an SVG. Four causes:

- The font was chosen by its letters alone. Arial Unicode has the letters of Telugu and Bengali but not the rules that join them, and was often found first. A font must now have the rules too; one without them is used only if there is no other.
- A line in two scripts was shaped by the rules of the first, and Arabic after Latin was drawn backwards. Lines are now split by direction and script.
- Marks were drawn on the line instead of where the font places them.
- One shape can stand for different letters, but its text was recorded once per font, so copying or searching a PDF gave wrong letters in seven of ten scripts tried. Each use has its own record now. Fonts with CFF outlines can't have this and keep one text for each shape.

This covers documents saved as PDF, PDF watermarks, headers, page numbers, form fields and text placed on pages, labels under pictures, and SVG. Picture watermarks refused every script Filewirl's own font lacks; they use the computer's fonts now. Some fonts also call a mark 0 wide and give it room only when it is used, as Nirmala UI on Windows does; the PDF kept the 0, so readers put a space inside the word. It has the real width now. Tests write 11 scripts to PDF and read them back, and compare shapes alone and beside Latin text. All 11 must run in the checks on all three systems; on another computer a script without an installed font is named and left out. An SVG that places letters one by one and mixes scripts is still shaped by its first script. Reading a PDF, a line that mixes Arabic or Hebrew with other text can come out in another word order, because a PDF records where words are, not how the line reads.

### R29 Parts of Office files left out without a word

Repro: convert a Word file with a header, a footer and comments, a presentation with a chart, or a workbook with cell comments. The result lacked them and said nothing. Conversions keep the text and structure and never promised these parts, but a result has to say what it lacks. It now names headers and footers (unless they only count pages), comments, charts, SmartArt, embedded objects and, for sheets, pictures. A sheet with one row gives an empty list in JSON when the first row holds the names; the result says that too. In RTF, text boxes were dropped and text deleted with changes tracked came back; both are fixed. The old XLS format is not checked for charts or comments.

### R30 Old AVI films called damaged on a Mac

A plain MPEG-4 film in AVI was refused with "It may be damaged" unless FFmpeg was installed. AVI keeps the film's decoding header in its first picture. Filewirl copies the film to MOV for Apple's decoder, which needs the header in the index, and the media engine was built without the part that moves it there (`extract_extradata`). It has it now.

Apple's decoder reads no MPEG-4 with B-frames, which many DivX and Xvid films use. The message says so and names FFmpeg.

The file check counted any refusal of MPEG-4 as a codec the system lacks, so it passed. On macOS only AV1 may be refused now, and a film with B-frames must get the right message.

### R31 Videos changed colour

A film stores its colours by one of two rules, and a label says which. Filewirl didn't say which rule it read or wrote, so strong colours moved by 20 to 50 of 255: a green of 191 became 160 or 224.

- macOS without FFmpeg: every MP4, MOV and M4V that was cropped, turned, flipped, reshaped or joined, or made from WebM, MKV or a GIF. Apple's converter was handed BT.601 and took it for BT.709. macOS 15 and 26 also shift the colours of a film whose label isn't complete.
- Windows: MP4 and MOV files had no label, because Windows' encoder writes none, and some held the full brightness range that players don't expect there. H.264 films recorded in full range came out too bright in every tool.
- Every system: JPG frames of HD films in BT.709; GIFs, frames and smaller sizes of HD films without a label; and HD GIFs saved as WebM.
- With an older FFmpeg installed: joined films and films without a label, because its `scale` filter doesn't label what it makes.

One module (`video_colour.rs`) now says both rules for conversions, joins, splits, frames and previews. A film without a label is read as players read it: BT.709 for HD, BT.601 for the rest.

`scripts/check-video-colours.py` writes 18 films and GIFs with known colours, runs them through the video tools in 198 combinations, or 234 on macOS, and reads each result by the rules it declares. A difference over 10 of 255 fails. It runs on all three systems, with and without FFmpeg.

### R32 A sound video called damaged, or never finished, on a Mac

Apple's decoder sometimes lets go of a good film and gives the same error as for a damaged one. In about 1,150 conversions on GitHub's Macs it happened 28 times, and twice again on the next try, after which Filewirl gave up. It now tries up to five times, further and further apart. A damaged film is still refused in a few seconds.

On one of those Macs the video system stopped answering for every program, and the job waited for ever. A job now ends with a message after a minute without an answer, and Cancel works during that minute.

GitHub's Macs are virtual machines, and after about 670 video jobs in a row each further one took 30 seconds or more there. Every sampled job was waiting in Apple's code for video in virtual machines (`VTParavirtualizationIsRunningInGuest`), before Filewirl's part began. That code isn't used on a real Mac, and no job failed. The dropouts and the stop above were also seen only on these machines.

### R33 Escape did not close Wirl's result

Once in a run of the drag test, File Explorer still had the keyboard after a drop, so Escape and Enter went there and the result stayed up. Wirl asked Windows for the keyboard once, while the drag was ending, and Windows can refuse then. It now asks up to six times in a second and a half, and stops when another window comes to the front or a new drag begins.

The test now checks who has the keyboard. The fault is rare: neither the old nor the new version showed it in 60 further runs each, so the screenshot of the failed run is the evidence for its cause.

### R34 A waiting job could be overtaken

Jobs of the Mac app, Studio and the command line take turns. A waiting one looked 25 times a second whether it was its turn, and one that had just started could take the place first. With three started side by side, some waited 20 to 46 seconds while 30 others ran. The one at the front of the line now keeps its place.

### R35 Pull requests tested another media engine

Pull requests built the Windows and Linux packages with the internal media engine, which has more formats than the published one. So the new tests of every Wirl action and Studio request met the published one only when the release was built, and stopped there on Linux: MP4 with H.264 and AAC needs an installed FFmpeg, as the app said.

Pull requests now build with the published engine. The tests accept that message where FFmpeg is missing, and run once more with FFmpeg, where nothing may be refused.

### R36 Videos too bright on Intel Macs, and Motion JPEG shifted

Found by running the colour check on the finished disk image on an Intel Mac. The check had only run on Apple silicon.

- MP4, MOV and M4V files made there without FFmpeg from WebM, MKV, AVI or a GIF, or with a crop, turn, flip, new shape or join, came out too bright, so light grey became white. The movie handed to Apple's converter is Motion JPEG, which uses all 256 steps of brightness. The decoder on Intel Macs hands those on unchanged, and the converter saves them as the limited range. HEVC is saved as full range there and was right.
- On every Mac without FFmpeg, a Motion JPEG film from an older camera, saved as MP4 with no other change, went straight to Apple's converter, which took it for BT.709: a green of 191 became 161.

- ProRes made without FFmpeg from the same films had wrong colours too. On Apple silicon with macOS 15 and 26 the converter saves full-range pictures 255/219 times too bright, so a grey of 191 became 223. That includes a full-range MP4 or MOV with no other change. On Intel the brightness was right, but the converter read the movie as BT.601: a cyan of 0, 191, 191 became 27, 195, 177. macOS 27 on Apple silicon is right.

Filewirl now asks the Mac it runs on, with a film of a single light grey of 4 KB, and prepares the movie for the answer. Films that the converter would shift take the same route as WebM. The media engine has one more filter for this, `colorchannelmixer`. The colour check has two Motion JPEG films, and HEVC and ProRes on macOS, and Tool verification runs on an Intel Mac too.

### R37 Changing speed failed with an older FFmpeg

With the FFmpeg 4.4 of Ubuntu 22.04 installed, a video saved as MP4 at another speed was refused as damaged. Filewirl used a name for the film's own frame rate that this version doesn't know. It now gives the rate itself. Found by the new run with FFmpeg in R35, which uses that version.

The colour check, now part of that run, found 8 of 198 results with the wrong brightness: JPG frames of films in BT.709, where light grey became darker, and MP4 or MOV from a full-range WebM, where it became white. This version's `scale` leaves the range alone when the pixel format stays the same or the matrix changes. Filewirl now goes through red, green and blue with an installed FFmpeg.

Without FFmpeg, the message for M4A and AAC sound on Linux didn't say that installing it helps. It does now.

## Limits that stay

Every remaining limit, what it is for and what happens there. "Memory" limits are the ones in R18.

| Where | Limit | Why |
| --- | --- | --- |
| Picture, pixels and file size | Memory | The picture is held whole while it is worked on |
| Picture, side | 65,535 | The most GIF and many readers allow |
| JPG and WebP results | 65,500 and 16,383 a side | The formats and their readers |
| AVIF, HEIC and JPEG XL results | What their encoders take; JPEG XL at least 2 × 2 | The encoders |
| ICO | 256 a side, 16 sizes | The format |
| GIF | 200 million pixels, 65,535 frames; new width 4,096; 20 billion pixels over all frames when editing | Drawing time |
| SVG | 128 MB, 1 million shapes, 256 levels, drawn at up to 100 million pixels | Files made to never finish |
| Colour profile | 16 MB | Real ones reach a few megabytes. A larger one is ignored with a note |
| Photo details | 4 MB | Larger ones are left out with a note |
| Areas hidden in a picture | 64 | One list in one job |
| Combine and Images to PDF | 10,000 files; together within memory | One result |
| Split a picture | 10,000 tiles | One folder |
| PDF, file size | Memory, 1 GB or more | The PDF is held whole |
| PDF, pages | 50,000; 5,000 in the editor and for pages rebuilt by redaction | Time |
| PDFs merged at once | 1,000 | Open files |
| PDF page saved as a picture | 30,000 a side, 200 million pixels | Memory for the drawing |
| Items placed in a PDF | 500, pictures fitted to 8,192 a side | One list in one job |
| Spreadsheet | 20 million cells, 256 MB of text, 1 GB unpacked, 4,096 sheets | Memory. Excel's own row and column limits also apply to XLSX |
| Office document part | 256 MB, 400 levels | Files made to exhaust memory |
| Data file | Memory; indented JSON up to 512 MB | Memory |
| Subtitles | 20 MB, 200,000 lines | Memory |
| QR code | 2,900 bytes of text; 10,000 codes from one list | The format |
| Frames from a video | 99,999 | The five digits in the names |
| Parts of a sound or video | 5,000 | One folder |
| Parts of a data file, of a split file | 10,000 and 9,999 | One folder, and the numbering |
| Archive | 1 million entries, 256 levels, 64 GB or 1,000 times its size | Files made to fill the disk |
| Files in one selection | 10,000 | The list in the window |

Tools that read a file in passing have no size limit: archives, checksums, duplicates, comparison, renaming, split and join, encoding to Base64, sound and video. Free disk space is checked before and while writing.

A limit refuses the job before anything is written, names the number, and leaves the original alone.

## Checks

Results of commit `090f255`, where all 86 checks passed. Later commits change documents and tests, and what R36 describes, which was checked again.

| Check | What it covers | Result |
| --- | --- | --- |
| `scripts/check-picture-variants.py` | Unusual but valid pictures | All passed: 112 on macOS, 110 on Windows and on Linux. 1.2.0 passed 39 of the first 75 |
| `scripts/check-video-colours.py` | 176 combinations of films with known colours and video tools | All kept their colours on each system. Linux without FFmpeg can make 63 of them |
| `scripts/check-file-variants.py` | 275 text, table, data, document, archive, PDF, sound and video files, written by other libraries | None failed. Not run for a missing codec: 2 on macOS, 5 on Windows, 8 on Linux. Most of these pass once FFmpeg is installed |
| `scripts/sweep-all-tools.py --edges` | All 89 tools with odd file names, a second run, a locked folder, damaged input and three files at once | No problems on any system. Windows has no locked folder check |
| Setting checks | 227 settings, with the result opened by another program | None failed. Passed: 224 on macOS, 213 on Windows and on Linux. The rest belong to another system or need a program that was missing |
| Tools and formats | Each tool with each format it lists | None failed. Passed: 296 on macOS, 292 on Windows, 265 on Linux. No sample file: 21 on macOS and Windows, 32 on Linux, mostly HEIC for text recognition and old Excel files |
| Damaged files | Valid files with bytes changed, cut or repeated | 4,260 runs on each system and 63,900 more on Windows. No crash, hang or leftover file |
| Large input | Sizes, batches of up to 1,000 files, files over 4 GB, archives with 70,000 entries | No problems on any system |
| Engine and command line tests | | macOS 649, Linux 638, Windows 626 passed. None failed or skipped |
| macOS app tests | Wirl, the result card, gestures, settings | 397 passed |
| Studio tests | | macOS 142, Linux 140, Windows 119 passed. One is ignored on each: it needs the files of a published release |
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
