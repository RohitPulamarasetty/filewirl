# Tool inventory

Source: `apps/studio/src/toolRegistry.json` (72 entries). Settings were read from the Studio workspaces and the engine option structs, not from the README. Read from code only; the tools were not run for this document.

Where settings live:

- Image tools: `apps/studio/src/App.svelte`; `crates/core/src/types.rs` (`Options`)
- Combine, split, images to PDF, GIF frames: `CombineWorkspace.svelte`, `SplitWorkspace.svelte`, `ImagesPdfWorkspace.svelte`, `AnimationWorkspace.svelte`; `combine.rs`, `split.rs`, `image_pdf.rs`, `animation.rs`
- PDF tools: `PdfToolsWorkspace.svelte`; `pdf_tools.rs`, `pdf_stamp.rs`, `pdf_images.rs`, `pdf_render.rs`
- All other tools: `FilesWorkspace.svelte`; `crates/core/src/files/mod.rs` (`FileToolOptions`), `files/table_edit.rs`

Availability depends on the platform and media engine for HEIC (image input and output), MP3/Opus/AAC output and most video work (`files/media.rs`, `files/system_video.rs`, `docs/media-compatibility.md`).

Image outputs ("images" below): JPEG, PNG, WebP, AVIF, JXL, TIFF, BMP, ICO, GIF; HEIC where the OS can encode it. The "Full image editor" view combines every image panel.

## Convert

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Convert images (`convert`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | output format; per format: JPEG/AVIF/HEIC quality, WebP lossless or lossy + quality, PNG compression (fast/balanced/high), GIF transparency (hard edges+cutoff / matte / keep), ICO sizes; target size in KB with minimum quality and optional downscaling (JPEG or lossy WebP); colour profile (keep / sRGB); JPEG background; print DPI (JPEG/PNG); metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |

## Optimise

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Compress images (`compress`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | output format; per format: JPEG/AVIF/HEIC quality, WebP lossless or lossy + quality, PNG compression (fast/balanced/high), GIF transparency (hard edges+cutoff / matte / keep), ICO sizes; target size in KB with minimum quality and optional downscaling (JPEG or lossy WebP); colour profile (keep / sRGB); JPEG background; print DPI (JPEG/PNG); metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |

## Edit

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Resize images (`resize`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | maximum width / fit within bounds / exact dimensions / percentage; presets 1920/1280/800 px; allow enlargement; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |
| Crop images (`crop`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | visual crop, freeform or 1:1, 4:3, 3:4, 3:2, 2:3, 16:9, 9:16; numeric X/Y/width/height; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |
| Rotate and flip (`rotate`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | rotate 0/90/180/270; flip horizontal/vertical; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |
| Adjust colours (`adjust`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | grayscale, exposure, contrast, saturation, auto levels, sharpen 0-100, noise reduction 0-100; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |
| Enhance images (`enhance`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | same panel as Adjust colours; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |

## Privacy

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Watermark images (`watermark`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | text (font size, opacity, colour, margin, 9 anchors) and/or image (width %, opacity, margin, anchor, enlarge); metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |
| Image metadata (`metadata`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | view EXIF fields of original or result; keep groups (artist, camera, capture time, GPS), everything else removed; format settings as Convert; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |
| Blur and redact (`redact`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | up to 64 areas; pixelate / blur / solid fill; strength 10-100%; fill colour; pixels are replaced; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |

## Create

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Canvas and borders (`canvas`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | images | canvas width/height, image anchor, transparent or colour background; border width and colour; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |
| Extract colours (`palette`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | palette view and hex values (no file export setting) | source version; 1, 3, 5, 8, 12 or 16 colours |
| Create icons (`icons`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | ICO | icon size list (default 16,32,48,64,128,256; up to 16, max 256 px), allow enlargement, format settings; metadata retention (keep authorship / camera / capture time / location), save beside originals or to a folder, custom filename template + start index |
| Combine images (`combine`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | PNG, JPEG, WebP | arrangement (row, column, grid presets), columns/rows, image size, spacing 0-200 px, outer padding, background colour or transparent, fit (contain/cover), alignment, file-name labels + size/colour, quality, name, destination. Also covers collage and contact sheet |
| Split image (`split`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | PNG, JPEG, WebP tiles in a new folder | grid (columns, rows, presets) or fixed tile size; format; quality; background under transparency; folder name; destination |
| Images to PDF (`images-pdf`) | all 12 image formats (JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JXL, JP2, HEIC; still images) | PDF | one combined or one per image; page A3/A4/A5/Letter/Legal/image/custom mm; orientation; margins; fit/fill/stretch; images across/down and gap; alignment; page background; DPI (image-size pages); page numbers; JPEG compression + quality; title; author; destination |
| Extract GIF frames (`animation`) | gif | PNG frames (+ manifest) | frame number for one frame, or extract all frames |

## PDF

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Organise PDF pages (`pdf-organize`) | pdf | PDF | reorder, rotate, delete, duplicate pages (multiple sources), undo/redo, select by page numbers; destination, file name, lossless compression toggle, document details (keep/remove/edit) |
| Merge PDFs (`pdf-merge`) | pdf | PDF | document order, page rotate; destination, file name, lossless compression toggle, document details (keep/remove/edit) |
| Split PDF (`pdf-split`) | pdf | PDFs | every page / every N pages / ranges; destination, file name, lossless compression toggle, document details (keep/remove/edit) |
| PDF to images (`pdf-images`) | pdf | PNG, JPEG | format; 36-600 ppi (presets 72/150/300); all or chosen pages; JPEG quality 30-100; destination, name |
| Extract PDF pages (`pdf-extract`) | pdf | PDF | selected pages; destination, file name, lossless compression toggle, document details (keep/remove/edit) |
| Rotate PDF (`pdf-rotate`) | pdf | PDF | rotate chosen pages left/right; destination, file name, lossless compression toggle, document details (keep/remove/edit) |
| Compress PDF (`pdf-compress`) | pdf | PDF | level Recommended (q70, 2000 px) / Smallest (q50, 1400) / High (q85, 3000) / Lossless; document details; destination, name |
| PDF properties (`pdf-properties`) | pdf | PDF | keep / remove / set title, author, subject, keywords; lossless compression; destination, name |
| Protect PDF (`pdf-protect`) | pdf | PDF (AES-256) | password + confirm; allow printing; allow copying. Engine also has owner_password and edit permission, not exposed in Studio; destination, file name, lossless compression toggle, document details (keep/remove/edit) |
| Add page numbers (`pdf-number`) | pdf | PDF | style (number, Page n, ..., custom {n}/{total} format); 9 positions; size 6-48 pt; start number; skip first page. Engine margin and colour are not exposed; destination, file name, lossless compression toggle, document details (keep/remove/edit) |
| Watermark PDF (`pdf-watermark`) | pdf | PDF | text only; size 12-200 pt; opacity 5-100%; 9 positions; diagonal; all or chosen pages. No image watermark; colour not exposed; destination, file name, lossless compression toggle, document details (keep/remove/edit) |
| Unlock PDF (`pdf-unlock`) | pdf | PDF | known password; destination, file name, lossless compression toggle, document details (keep/remove/edit) |

## Documents

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Extract PDF text (`pdf-text`) | pdf | TXT, MD, JSON | page list; password; destination. Text layer only (no OCR) |
| Crop PDF (`pdf-crop`) | pdf | PDF | top/right/bottom/left margins in mm; page list. Sets CropBox only; hidden content remains |
| Convert documents (`document-convert`) | docx, docm, odt, rtf, md, txt, html, pdf | pdf, docx, odt, html, md, txt, rtf | save as; combine into one; PDF page size A4/Letter; line endings for TXT/MD; destination, name |
| Combine documents (`document-merge`) | pdf, docx, docm, odt, rtf, md, txt, html, epub, pptx, pptm, odp, xlsx, xlsm, xlsb, xls, ods, csv, tsv | pdf, docx, odt, html, md, txt, rtf | save as; include speaker notes; PDF page size; line endings; destination, name |
| Convert ebooks (`ebook-convert`) | epub | pdf, docx, odt, html, md, txt, rtf | save as; combine; PDF page size; line endings; destination |
| Extract embedded media (`office-media`) | docx, docm, pptx, pptm, xlsx, xlsm, odt, odp, ods, epub, pdf | original embedded files | no settings; destination |

## Spreadsheets

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Convert spreadsheets (`sheet-convert`) | xlsx, xlsm, xlsb, xls, ods, csv, tsv, json, yaml, toml, xml | xlsx, csv, tsv, json, html, md, pdf, docx, odt, txt | save as; sheet choice; output delimiter; header row (JSON); PDF page size; line endings; for CSV-like input: column delimiter (auto , ; tab \|) and text encoding |
| Combine spreadsheets (`sheet-merge`) | xlsx, xlsm, xlsb, xls, ods, csv, tsv, json, yaml, toml, xml | XLSX | for CSV-like input: column delimiter (auto , ; tab \|) and text encoding; name; destination |
| Edit a table (`sheet-edit`) | xlsx, xlsm, xlsb, xls, ods, csv, tsv, json, yaml, toml, xml | csv, tsv, xlsx, json | keep/rename columns; find/replace (column, whole cell, case); one filter (12 operators); sort; trim; remove empty rows/columns; remove duplicates; fill empty; transpose; formula protection; header; sheet; delimiter; for CSV-like input: column delimiter (auto , ; tab \|) and text encoding |
| Merge CSV files (`csv-merge`) | csv, tsv | csv, tsv | save as; header row; name |
| Split CSV (`csv-split`) | csv, tsv | csv, tsv | rows per file; header row |
| Clean CSV (`csv-clean`) | csv, tsv | csv, tsv | save as; trim; remove empty rows; remove duplicates |

## Presentations

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Convert presentations (`slides-convert`) | pptx, pptm, odp | pdf, docx, odt, html, md, txt, rtf | save as; combine; speaker notes; PDF page size; line endings |

## Data

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Convert data files (`data-convert`) | json, jsonl, yaml, toml, xml, csv, tsv | json, jsonl, yaml, toml, xml, csv, tsv, xlsx, html, md | save as; readable/compact (JSON, TOML, XML); indent 2/4/8 (JSON); line endings |
| Format or minify data (`data-format`) | json, jsonl, yaml, toml, xml | same format | readable/compact; JSON indent 2/4/8 |
| Fix text encoding (`text-encoding`) | txt, csv, tsv, md, html, xml, json, srt, log | UTF-8 text | original encoding (auto or 8 choices); line endings LF/CRLF/keep |
| Base64 encode or decode (`base64`) | any file | text or decoded file | encode / decode; name |

## Archives

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Create an archive (`archive-create`) | any file | zip, 7z, tar, tar.gz, tar.bz2, tar.xz | format; level none/fast/balanced/smallest; AES-256 password (ZIP, 7Z); name; folders accepted |
| Extract an archive (`archive-extract`) | zip, 7z, tar, tar.gz, tar.bz2, tar.xz, gz, bz2, xz | files and folders | password; choose entries from listing |
| Check an archive (`archive-test`) | zip, 7z, tar, tar.gz, tar.bz2, tar.xz, gz, bz2, xz | TXT report | password |
| Convert archives (`archive-convert`) | zip, 7z, tar, tar.gz, tar.bz2, tar.xz | zip, 7z, tar, tar.gz, tar.bz2, tar.xz | format; level; input password (output is not protected) |

## Audio

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Convert audio (`audio-convert`) | mp3, m4a, aac, wav, flac, ogg, aiff, caf, mp4, mov, m4v, mkv, webm | wav, flac, mp3, opus, m4a, alac, aac, aiff, caf | save as; quality 128/192/256 kbps or custom 64-320 (m4a, aac, mp3, opus); start/end trim; volume -30..+20 dB; peak normalise to -1 dB; channels keep/mono/stereo; sample rate keep/22.05/44.1/48/96 kHz; fade in/out; shorten silences (threshold -60/-45/-30 dB; pauses 0.3/0.7/1.5/3 s); speed 0.5-3x keeping pitch; combine into one |
| Join audio (`audio-merge`) | mp3, m4a, aac, wav, flac, ogg, aiff, caf, mp4, mov, m4v, mkv, webm | wav, flac, mp3, opus, m4a, alac, aac, aiff, caf | as Convert audio minus per-recording trim, fades, peak normalise, speed, silence; name |
| Split audio (`audio-split`) | mp3, m4a, aac, wav, flac, ogg, aiff, caf, mp4, mov, m4v, mkv, webm | wav, flac, mp3, opus, m4a, alac, aac, aiff, caf | save as; part length; quality/bitrate |
| Edit audio tags (`audio-tags`) | mp3, m4a, flac, ogg, opus | same format | title, artist, album, year, track, genre, album artist, composer, comment (empty removes on a single file). No cover art editing |

## Video

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Convert video (`video-convert`) | mp4, mov, m4v, 3gp, mkv, webm, avi | mp4, mov, m4v, webm, mkv, gif | save as; resolution keep/4K/1080/720/480; quality or custom bitrate; frame rate; mute; aspect 16:9, 9:16, 1:1, 4:3, 4:5, 21:9 (crop/pad); rotate; flip; pixel crop; start/end. With macOS system converter only: size/codec presets and trim |
| Split video (`video-split`) | mp4, mov, m4v, 3gp, mkv, webm, avi | mp4, mov, m4v, webm, mkv | save as; part length; resolution; quality; mute |
| Join videos (`video-merge`) | mp4, mov, m4v, 3gp, mkv, webm, avi | mp4, mov, m4v, webm, mkv | save as; resolution; quality; frame rate; mute |
| Edit a GIF (`video-gif-edit`) | gif | GIF | width 800/640/480/320/240; speed 0.5-3x; max frame rate; colours 256/128/64/32 |
| Video to pictures (`video-frames`) | mp4, mov, m4v, 3gp, mkv, webm, avi | JPG, PNG | one picture at a time or a series (from/to, 1-30 per second); size keep/1080/720/480 |
| Video to audio (`video-audio`) | mp4, mov, m4v, 3gp, mkv, webm, avi | wav, flac, mp3, opus, m4a, alac, aac, aiff, caf | save as; quality 128/192/256 kbps or custom 64-320 (m4a, aac, mp3, opus); start/end trim; volume -30..+20 dB; peak normalise to -1 dB; channels keep/mono/stereo; sample rate keep/22.05/44.1/48/96 kHz; fade in/out; shorten silences (threshold -60/-45/-30 dB; pauses 0.3/0.7/1.5/3 s); speed |
| Remove sound from video (`video-mute`) | mp4, mov, m4v, 3gp, webm, mkv | same container, picture not re-encoded | no settings |

## Utilities

| Tool (id) | Inputs | Outputs | Settings implemented |
| --- | --- | --- | --- |
| Verify a file (`checksum`) | any file | on-screen SHA-256 | paste expected hash to compare |
| Checksum manifest (`file-hashes`) | any file | checksum list | algorithm SHA-256/512/1, MD5; destination, name |
| Verify a checksum list (`hash-verify`) | sha256, sha512, sha1, md5, txt | TXT report | no settings |
| Find duplicates (`duplicates`) | any file | CSV report (nothing deleted) | also find look-alike pictures; likeness 2/6/10 |
| Compare files (`file-compare`) | any file | TXT report | no settings; byte and text-line comparison |
| Rename files (`batch-rename`) | any file | renamed copies or originals | pattern {name} {n} {date} {folder} {ext}; find/replace; letter case; start number; digits; copies or in place; live preview |
| File information (`file-report`) | any file | CSV, TXT, JSON | format; per file name, type, bytes, dates, checksum, extension mismatch |
| Split a file (`file-split`) | any file | numbered parts | part size 10/25/100/650/2000/4000 MB |
| Make QR codes (`qr-create`) | txt, csv, md | PNG, SVG | typed text or one code per line of a file; size 512/1024/2048; error correction low-high; name |
| Read QR codes (`qr-read`) | png, jpeg, jpg, webp, heic, heif, avif, tiff, bmp, gif | TXT, CSV, JSON | format; destination |
| Join file parts (`file-join`) | any file | the original file | name; destination |
