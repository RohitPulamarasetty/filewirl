# Everyday readiness

Written by `scripts/readiness-matrix.py` from runs of the real Studio window.
Tested: 0.9.0 before release: tools at commit 70d3f0c, flows at commit fa33f90, macOS 27.2 on Apple silicon.

89 verified on macos, of 89 tools. 28 of 28 everyday flows passed.

## What "Verified on macOS" means

The app's own window opened the tool, loaded real files, and a driver pressed or
changed each control it could reach, ran the tool after each change, and read
the saved files with software that is not Filewirl's. It does **not** mean that
a person used a mouse, that native choosers or Finder were involved, or that the
window was used on Windows or Linux. Those systems are covered by the automated
package and engine tests in CI, described in [tool verification](tool-verification.md).

- **Controls**: different settings pressed or changed.
- **Changes**: times the tool ran with one of them changed, boundaries included.
- **Changed the file**: how many of those an independent reader saw in the output.
- **Refused**: values that were turned down with a reason before anything ran.

## Tools

| Tool | Opens | Controls | Changes | Changed the file | Refused | Its own flow | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Convert images | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 30 | 84 | 67 | 1 | – | Verified on macOS |
| Compress images | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 39 | 95 | 73 | 1 | – | Verified on macOS |
| Resize images | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 14 | 22 | 13 | 1 | – | Verified on macOS |
| Crop images | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 18 | 25 | 23 | 8 | – | Verified on macOS |
| Rotate and flip | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 12 | 14 | 12 | – | – | Verified on macOS |
| Adjust colours | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 37 | 56 | 54 | – | – | Verified on macOS |
| Enhance images | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 37 | 57 | 55 | – | – | Verified on macOS |
| Watermark images | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 27 | 37 | 35 | 2 | – | Verified on macOS |
| Canvas and borders | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 24 | 32 | 30 | – | – | Verified on macOS |
| Image metadata | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 38 | 82 | 61 | 2 | – | Verified on macOS |
| Blur and redact | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 13 | 15 | 11 | 2 | – | Verified on macOS |
| Extract colours | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | – | – | – | – | the four colours came back: ['#148C50', '#1E5AC8', '#DC1E28', '#F0C828'] | Verified on macOS |
| Create icons | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 31 | 84 | 65 | 1 | – | Verified on macOS |
| Combine images | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 39 | 65 | 55 | – | – | Verified on macOS |
| Split image | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 20 | 30 | 25 | – | – | Verified on macOS |
| Images to PDF | jpeg, png, webp, tiff, bmp, ico, gif, svg and 4 more | 30 | 50 | 43 | 1 | – | Verified on macOS |
| Extract GIF frames | gif | – | – | – | – | frame 4 and all 6 frames match, pixel for pixel | Verified on macOS |
| Organise PDF pages | pdf | 5 | 5 | 5 | – | – | Verified on macOS |
| Merge PDFs | pdf | 6 | 6 | 6 | – | – | Verified on macOS |
| Split PDF | pdf | 14 | 16 | 13 | – | – | Verified on macOS |
| PDF to images | pdf | 11 | 13 | 12 | – | – | Verified on macOS |
| Extract PDF pages | pdf | 5 | 5 | 4 | – | – | Verified on macOS |
| Rotate PDF | pdf | 4 | 4 | 4 | – | – | Verified on macOS |
| Compress PDF | pdf | 6 | 6 | 6 | – | – | Verified on macOS |
| PDF properties | pdf | 9 | 9 | 9 | – | – | Verified on macOS |
| Protect PDF | pdf | 10 | 10 | 10 | 2 | – | Verified on macOS |
| Add page numbers | pdf | 24 | 33 | 33 | 1 | – | Verified on macOS |
| Watermark PDF | pdf | 29 | 37 | 37 | – | – | Verified on macOS |
| Sign and add to PDF | pdf | – | – | – | – | 14 kinds drawn: {'Signature': 442, 'Initials': 173, 'Date': 529, 'Text': 86, 'Picture': 3… | Verified on macOS |
| Fill PDF form | pdf | 7 | 8 | 8 | 1 | – | Verified on macOS |
| Redact PDF | pdf | 22 | 22 | 13 | 4 | – | Verified on macOS |
| Headers and footers | pdf | 20 | 24 | 23 | – | – | Verified on macOS |
| Image watermark on PDF | pdf | – | – | – | – | 6 pages marked, then page 2 only | Verified on macOS |
| Resize PDF pages | pdf | 13 | 22 | 18 | 1 | – | Verified on macOS |
| Extract PDF text | pdf | 5 | 6 | 5 | – | – | Verified on macOS |
| Pages per sheet | pdf | 15 | 17 | 16 | – | – | Verified on macOS |
| Read text in scans | pdf, png, jpeg, jpg, webp, heic, heif, avif and 3 more | 6 | 44 | 10 | – | – | Verified on macOS |
| Crop PDF | pdf | 10 | 13 | 12 | 4 | – | Verified on macOS |
| Compress PDF to a size | pdf | 11 | 13 | 5 | – | – | Verified on macOS |
| Unlock PDF | pdf | 4 | 4 | 2 | – | – | Verified on macOS |
| Convert documents | docx, docm, odt, rtf, md, txt, html, pdf | 5 | 10 | 10 | – | – | Verified on macOS |
| Combine documents | pdf, docx, docm, odt, rtf, md, txt, html and 11 more | 6 | 12 | 12 | – | – | Verified on macOS |
| Convert ebooks | epub | 5 | 11 | 11 | – | – | Verified on macOS |
| Extract embedded media | docx, docm, pptx, pptm, xlsx, xlsm, odt, odp and 3 more | 2 | 2 | 2 | – | – | Verified on macOS |
| Convert spreadsheets | xlsx, xlsm, xlsb, xls, ods, csv, tsv, json and 3 more | 9 | 18 | 18 | – | – | Verified on macOS |
| Combine spreadsheets | xlsx, xlsm, xlsb, xls, ods, csv, tsv, json and 3 more | 4 | 15 | 6 | – | – | Verified on macOS |
| Edit a table | xlsx, xlsm, xlsb, xls, ods, csv, tsv, json and 3 more | 43 | 63 | 41 | 4 | – | Verified on macOS |
| Merge CSV files | csv, tsv | 4 | 4 | 4 | – | – | Verified on macOS |
| Split CSV | csv, tsv | 6 | 7 | 7 | – | – | Verified on macOS |
| Clean CSV | csv, tsv | 6 | 6 | 6 | – | – | Verified on macOS |
| Convert presentations | pptx, pptm, odp | 6 | 12 | 12 | – | – | Verified on macOS |
| Convert data files | json, jsonl, yaml, toml, xml, csv, tsv | 5 | 13 | 12 | – | – | Verified on macOS |
| Format or minify data | json, jsonl, yaml, toml, xml | 5 | 5 | 5 | – | – | Verified on macOS |
| Fix text encoding | txt, csv, tsv, md, html, xml, json, srt and 1 more | 5 | 12 | 10 | – | – | Verified on macOS |
| Base64 encode or decode | any_regular_file | 3 | 3 | 3 | – | – | Verified on macOS |
| Create an archive | any_regular_file | 7 | 11 | 9 | 1 | – | Verified on macOS |
| Extract an archive | zip, 7z, tar, tar.gz, tar.bz2, tar.xz, gz, bz2 and 1 more | 2 | 2 | 1 | – | – | Verified on macOS |
| Check an archive | zip, 7z, tar, tar.gz, tar.bz2, tar.xz, gz, bz2 and 1 more | 3 | 3 | 2 | – | – | Verified on macOS |
| Convert archives | zip, 7z, tar, tar.gz, tar.bz2, tar.xz | 7 | 10 | 9 | – | – | Verified on macOS |
| Convert audio | mp3, m4a, aac, wav, flac, ogg, aiff, caf and 5 more | 33 | 49 | 39 | – | – | Verified on macOS |
| Join audio | mp3, m4a, aac, wav, flac, ogg, aiff, caf and 5 more | 22 | 31 | 27 | – | – | Verified on macOS |
| Split audio | mp3, m4a, aac, wav, flac, ogg, aiff, caf and 5 more | 11 | 18 | 16 | 1 | – | Verified on macOS |
| Edit audio tags | mp3, m4a, flac, ogg, opus | 11 | 11 | 11 | – | – | Verified on macOS |
| Convert video | mp4, mov, m4v, 3gp, mkv, webm, avi | 36 | 67 | 63 | 4 | – | Verified on macOS |
| Split video | mp4, mov, m4v, 3gp, mkv, webm, avi | 11 | 19 | 19 | 1 | – | Verified on macOS |
| Join videos | mp4, mov, m4v, 3gp, mkv, webm, avi | 8 | 20 | 19 | – | – | Verified on macOS |
| Edit a GIF | gif | 12 | 19 | 8 | – | – | Verified on macOS |
| Video to pictures | mp4, mov, m4v, 3gp, mkv, webm, avi | 10 | 12 | 9 | 3 | – | Verified on macOS |
| Video to audio | mp4, mov, m4v, 3gp, mkv, webm, avi | 33 | 49 | 39 | – | – | Verified on macOS |
| Remove sound from video | mp4, mov, m4v, 3gp, webm, mkv | 2 | 2 | 2 | – | – | Verified on macOS |
| Add audio to video | mp4, mov, m4v, 3gp, mkv, webm, avi, mp3 and 7 more | 12 | 19 | 19 | – | – | Verified on macOS |
| Remove media metadata | mp3, aac, flac, wav, aiff, caf, ogg, opus and 7 more | 4 | 4 | 3 | – | – | Verified on macOS |
| Verify a file | any_regular_file | – | – | – | – | both sums right; Match, No match and “Enter a complete 64-character SHA-256 checksum.” | Verified on macOS |
| Checksum manifest | any_regular_file | 2 | 4 | 4 | – | – | Verified on macOS |
| Verify a checksum list | sha256, sha512, sha1, md5, txt | 1 | 1 | 1 | – | – | Verified on macOS |
| Find duplicates | any_regular_file | 4 | 4 | 2 | – | – | Verified on macOS |
| Compare files | any_regular_file | 3 | 3 | 3 | – | – | Verified on macOS |
| Rename files | any_regular_file | 24 | 27 | 22 | – | – | Verified on macOS |
| File information | any_regular_file | 2 | 3 | 3 | – | – | Verified on macOS |
| Split a file | any_regular_file | 4 | 5 | 4 | 1 | – | Verified on macOS |
| Make QR codes | txt, csv, md | 6 | 6 | 6 | – | – | Verified on macOS |
| Read QR codes | png, jpeg, jpg, webp, heic, heif, avif, tiff and 2 more | 3 | 4 | 4 | – | – | Verified on macOS |
| Make barcodes | txt, csv, md | 5 | 11 | 11 | – | – | Verified on macOS |
| Read barcodes | png, jpeg, jpg, webp, heic, heif, avif, tiff and 2 more | 3 | 4 | 4 | – | – | Verified on macOS |
| Convert subtitles | srt, vtt, ass, ssa | 7 | 14 | 14 | – | – | Verified on macOS |
| Extract subtitles | mkv, webm, mp4, mov, m4v | 3 | 4 | 4 | – | – | Verified on macOS |
| Add subtitles to video | mkv, webm, mp4, mov, m4v, srt, vtt, ass and 1 more | 8 | 15 | 15 | 1 | – | Verified on macOS |
| Repair PDF | pdf | 3 | 3 | 2 | – | – | Verified on macOS |
| Join file parts | any_regular_file | 1 | 1 | 1 | – | – | Verified on macOS |

## Everyday flows

| Flow | Result | What was seen |
| --- | --- | --- |
| cancel: convert | Passed | stopped in 0.1 s, nothing left behind |
| cancel: combine | Passed | stopped in 0.1 s, nothing left behind |
| cancel: images-pdf | Passed | stopped in 0.0 s, nothing left behind |
| cancel: pdf-compress | Passed | stopped in 0.2 s, nothing left behind |
| cancel: ocr | Passed | stopped in 0.1 s, nothing left behind |
| cancel: audio-convert | Passed | stopped in 0.0 s, nothing left behind |
| cancel: archive-create | Passed | stopped in 0.0 s, nothing left behind |
| away from a file tool while it works | Passed | 25 pages saved; the notice followed the work, closing it stopped nothing, and it left after 5.3 s |
| away from an image tool while it works | Passed | 6 pictures saved; the notice followed the work, closing it stopped nothing, and it left after 5.2 s |
| a photo of a page is shown before it is read | Passed | shown at 1240 by 900, and small in the tray |
| a tool used earlier does not announce another tool's work | Passed | two more tools ran after it, and nothing was announced twice |
| a failure gives its reason on the page and can be run again | Passed | twice the same reason, and it stays: ["This file isn't a readable document package."] |
| saving twice never replaces a file | Passed | annual report-edited-1.pdf, annual report-edited-2.pdf, annual report-edited.pdf |
| files: add, unusual names, move, remove, clear | Passed | Manage files (3) after adding the same file twice; the removed file was left out; cleared |
| files: a folder with folders inside, and an empty one | Passed | three nested photos added; the empty folder said: nothing here: nothing here has no files to open. |
| files: a mixed drop on Home says where each went | Passed | ['Opened files']: ['Use all files in File utilities', 'View Images tools', 'Convert images', 'Compress images', 'Resize images', 'Crop images', 'Rotate and flip', 'View PDF tools', 'Organise PDF page… |
| PDF pages: undo, redo, select, move, remove, reset, saved in that order | Passed | order, turn and blank page were in the saved file; undo, redo and reset matched |
| picture preview: zoom buttons, slider, typed value, Fit and 1:1 | Passed | fit 100%, in 110%, 1:1, 250%, highest 800% |
| video preview: play, pause, seek, step, mute and trim points | Passed | played, paused, stepped and sought; trimmed from 4.0 s to 3.0 s |
| table preview: search, sort by a heading, totals | Passed | an unmatched search says so; the column total opens |
| theme, sidebar and a favourite survive a restart | Passed | dark to light, kept after a restart; Settings offers 17 controls |
| History lists the run, opens it again, and clears | Passed | listed with Open and Use again; clearing asks first |
| Verify a file: sums match an independent reader, Compare says yes and no | Passed | both sums right; Match, No match and “Enter a complete 64-character SHA-256 checksum.” |
| GIF frames: the chosen frame and all frames are the right pictures | Passed | frame 4 and all 6 frames match, pixel for pixel |
| Colour palette: each size gives that many colours, taken from the picture | Passed | the four colours came back: ['#148C50', '#1E5AC8', '#DC1E28', '#F0C828'] |
| Watermark from a picture: on every page, or only those chosen | Passed | 6 pages marked, then page 2 only |
| Sign and add to PDF: every kind of mark is placed, drawn in the copy, undone and redone | Passed | 14 kinds drawn: {'Signature': 442, 'Initials': 173, 'Date': 529, 'Text': 86, 'Picture': 3031, 'Highlight': 538, 'Underline': 180, 'Strike out': 360, 'Pen': 313, 'Line': 441, 'Arrow': 460, 'Rectangle'… |
| keyboard: search opens with its shortcut, Escape closes it | Passed | found Convert documents for “pdf to word” |

## Changes that left the file as it was

Expected for many: a choice that only opens another field, a limit the test file
is already under, or a value equal to the default. They are listed so that a
person can judge.

### Convert images

- Quality / Custom = click: same file
- Image settings / Set a size limit = click: same file
- Image settings / Output format = JPEG Best for photographs.: the control still shows 'More formats'
- Image settings / Output format = PNG Lossless, with transparen…: the control still shows 'More formats'
- Image settings / Output format = GIF Simple graphics, up to 25…: the control still shows 'More formats'
- GIF transparency = : GIF transparency is no longer there
- Image settings / − = press: same file
- Image settings / Alpha cutoff = 77: same file
- Image settings / + = press: same file
- Image settings / Allow enlargement = click: same file

### Compress images

- Image settings / JPEG background = #3366cc: same file
- Image settings / JPEG background, HEX = #3366cc: same file
- Image settings / Output format = JPEG Best for photographs.: the control still shows 'More formats'
- Image settings / Output format = PNG Lossless, with transparen…: the control still shows 'More formats'
- Image settings / Output format = GIF Simple graphics, up to 25…: the control still shows 'More formats'
- GIF transparency = : GIF transparency is no longer there
- Image settings / − = press: same file
- Image settings / Alpha cutoff = 77: same file
- Image settings / + = press: same file
- Image settings / Allow enlargement = click: same file
- Quality / Custom = click: same file
- Image settings / Set a size limit = click: same file
- and 8 more of these

### Resize images

- Image settings / Resize image = click: same file
- Image settings / Resize method = Fit within bounds: same file
- Image settings / Height (px) = 1680: same file
- Image settings / + = press: same file
- Common sizes / 1920 px = click: same file
- Common sizes / 1280 px = click: same file
- Image settings / Width (px) = 1680: same file

### Crop images

- Image settings / Choose output folder = press: same file
- Image settings / + = press: same file

### Rotate and flip

- Image settings / Choose output folder = press: same file
- Image settings / + = press: same file

### Adjust colours

- Image settings / Choose output folder = press: same file
- Image settings / + = press: same file

### Enhance images

- Image settings / Choose output folder = press: same file
- Image settings / + = press: same file

### Watermark images

- Image settings / Choose output folder = press: same file
- Image settings / + = press: same file

### Canvas and borders

- Image settings / Choose output folder = press: same file
- Image settings / + = press: same file

### Image metadata

- Inspect version / Saved copy = click: same file
- Image settings / Inspect metadata = press: same file
- Image settings / Image metadata fields = Sample words: same file
- Image settings / Keep artist, copyright and description = click: same file
- Image settings / Allow enlargement = click: same file
- Quality / Custom = click: same file
- Image settings / JPEG background = #3366cc: same file
- Image settings / JPEG background, HEX = #3366cc: same file
- GIF transparency = : GIF transparency is no longer there
- Image settings / − = press: same file
- Image settings / Alpha cutoff = 77: same file
- Image settings / + = press: same file
- and 3 more of these

### Blur and redact

- Image settings / Add area = press: same file
- Image settings / Remove area 2 = press: same file
- Image settings / Choose output folder = press: same file
- Image settings / + = press: same file

### Create icons

- Quality / Custom = click: same file
- Image settings / JPEG background = #3366cc: same file
- Image settings / JPEG background, HEX = #3366cc: same file
- Image settings / Set a size limit = click: same file
- GIF transparency = : GIF transparency is no longer there
- Image settings / − = press: same file
- Image settings / Alpha cutoff = 77: same file
- Image settings / + = press: same file
- Image settings / Allow enlargement = click: same file
- Colour profile / Keep original = click: same file
- Image settings / Choose output folder = press: same file

### Combine images

- Alignment / Left = click: same file
- Alignment / Right = click: same file
- Arrangement / Columns = 300: same file
- Arrangement / + = press: same file
- Arrangement / Image size = Custom height: same file
- Arrangement / Change folder = press: same file
- Saved image / Open = press: Open is no longer there
- Saved image / Show in folder = press: Show in folder is no longer there

### Split image

- Split settings / Colour behind transparent areas = #3366cc: same file
- Split settings / Colour behind transparent areas, HEX = #3366cc: same file
- Split settings / Save to = Choose a folder…: the change was undone by itself: 'Choose a folder…' became 'chosen folder'
- Saved tiles / Open folder = press: Open folder is no longer there
- Saved tiles / Show in folder = press: Show in folder is no longer there

### Images to PDF

- Page size = Custom size: same file
- − = press: same file
- + = press: same file
- Spacing (mm) = 3: same file
- Spacing (mm) = 7: same file
- Save PDF / Selected folder = click: no control named '^(Beside the original\|Beside originals)$'

### Split PDF

- − = press: same file
- Largest file = 150.05: same file
- + = press: same file

### PDF to images

- Resolution / Custom = click: same file

### Extract PDF pages

- Keep bookmarks = click: same file

### Redact PDF

- Find / Emails = click: same file
- Find / Phones = click: same file
- Find / Cards = click: same file
- Words to find = page: same file
- Match case = click: same file
- Whole words only = click: same file
- Add an area to this page = press: same file
- Remove area 2 = press: same file
- Repeat area on / Range = click: same file

### Headers and footers

- Header / Date = 23 December 2026: same file

### Resize PDF pages

- Paper = Tabloid: no choice Tabloid
- Width = 294: no choice Custom size…
- Height = 178: no choice Custom size…
- Orientation / Landscape = click: same file

### Extract PDF text

- Password = s3cret-test: same file

### Pages per sheet

- Password = s3cret-test: same file

### Read text in scans

- Language of the text = American English: same file
- Language of the text = Arabic (Saudi Arabia): same file
- Language of the text = Arabic, Najdi (Saudi Arabia): same file
- Language of the text = Brazilian Portuguese: same file
- Language of the text = Cantonese, Simplified: same file
- Language of the text = Cantonese, Traditional: same file
- Language of the text = Chinese, Simplified: same file
- Language of the text = Chinese, Traditional: same file
- Language of the text = Czech (Czechia): same file
- Language of the text = Danish (Denmark): same file
- Language of the text = Dutch (Netherlands): same file
- Language of the text = European Spanish: same file
- and 23 more of these

### Crop PDF

- Trim white edges = press: same file

### Compress PDF to a size

- Common limits / 2 MB = click: same file
- Maximum size = 300.001: same file
- Maximum size unit / KB = click: same file
- Lowest picture quality = 20: same file
- Lowest picture quality = 42: same file
- Lowest picture quality = 95: same file
- Lowest picture quality, exact value = 42: same file
- PDF password = s3cret-test: same file

### Unlock PDF

- Compress losslessly = click: Compress losslessly is no longer there
- Document details / Remove = click: Remove is no longer there

### Combine spreadsheets

- Columns split by = Comma ,: same file
- Text encoding = UTF-8: same file
- Text encoding = Windows (Western): same file
- Text encoding = Latin-1: same file
- Text encoding = Shift JIS: same file
- Text encoding = GBK: same file
- Text encoding = Big5: same file
- Text encoding = EUC-KR: same file
- Text encoding = Windows (Cyrillic): same file

### Edit a table

- Columns / First row names the columns = click: same file
- In = : In is no longer there
- Find and replace / Match capitals = click: same file
- Find and replace / Replace with = Sample words: same file
- Column = : Column is no longer there
- Condition = : Condition is no longer there
- By = : By is no longer there
- Tidy up / Remove empty columns = click: same file
- Tidy up / Fill empty cells with… = click: same file
- Columns / Protect against formulas = click: same file
- Columns / Columns split by = Comma ,: same file
- Columns / Columns split by = Semicolon ;: same file
- and 10 more of these

### Convert data files

- Layout / Compact = click: same file

### Fix text encoding

- Original encoding = Windows (Western): same file
- Original encoding = Latin-1: same file

### Create an archive

- Compression / Fast = click: same file
- Compression / Smallest = click: same file

### Extract an archive

- Password = s3cret-test: same file

### Check an archive

- Password = s3cret-test: same file

### Convert archives

- Password = s3cret-test: same file

### Convert audio

- Quality / Custom Choose the bitrate = click: same file
- Bitrate = : Bitrate is no longer there
- Shorten silences = click: same file
- Silence is below / -60 dB = click: same file
- Silence is below / -30 dB = click: same file
- Pauses longer than / 0.3 s = click: same file
- Pauses longer than / 1.5 s = click: same file
- Pauses longer than / 3 s = click: same file
- Channels / Stereo = click: same file
- Sample rate / 44.1 kHz = click: same file

### Join audio

- Quality / Custom Choose the bitrate = click: same file
- Bitrate = : Bitrate is no longer there
- Channels / Stereo = click: same file
- Sample rate / 44.1 kHz = click: same file

### Split audio

- Quality / Custom Choose the bitrate = click: same file
- Bitrate = : Bitrate is no longer there

### Edit audio tags

- Comment = Sample words: failed: This file format didn't keep the comment tag, so nothing was saved. /

### Convert video

- Resolution = : Resolution is no longer there
- Quality = Best quality: same file

### Join videos

- Resolution = Up to 1080p: same file

### Edit a GIF

- Width = Up to 800 px: same file
- Width = Up to 640 px: same file
- Width = Up to 480 px: same file
- Width = Up to 320 px: same file
- Width = Up to 240 px: same file
- Frame rate = At most 10 per second: same file
- Frame rate = At most 15 per second: same file
- Frame rate = At most 24 per second: same file
- Colours / 128 = click: same file
- Colours / 64 = click: same file
- Colours / 32 = click: same file

### Video to pictures

- Size = Up to 1080p: same file
- Size = Up to 720p: same file
- Size = Up to 480p: same file

### Video to audio

- Quality / Custom Choose the bitrate = click: same file
- Bitrate = : Bitrate is no longer there
- Shorten silences = click: same file
- Silence is below / -60 dB = click: same file
- Silence is below / -30 dB = click: same file
- Pauses longer than / 0.3 s = click: same file
- Pauses longer than / 1.5 s = click: same file
- Pauses longer than / 3 s = click: same file
- Channels / Stereo = click: same file
- Sample rate / 48 kHz = click: same file

### Add audio to video

- Save as = WEBM: failed: WEBM can't hold this video's MPEG4 picture without re-encoding it. Save as MKV, or convert the video …

### Remove media metadata

- Keep cover picture = click: same file

### Find duplicates

- Likeness / Nearly identical = click: same file
- Likeness / Similar = click: same file

### Rename files

- Number files by / Name = click: same file
- Number files by / Date = click: same file
- Any letter case = click: same file
- Replace with = Sample words: same file
- How to rename / Rename originals = click: failed: nothing saved
- Cut from the start = 60: failed: Nothing would be left of harbour photo.jpg. Remove fewer characters. / That didn’t finish Nothing wou…
- Cut from the end = 60: failed: Nothing would be left of harbour photo.jpg. Remove fewer characters. / That didn’t finish Nothing wou…
- Letter case / lower case = click: same file

### Split a file

- Part size unit / GB = click: same file

### Make barcodes

- Barcode type = EAN-13 (12 or 13 digits): failed: EAN-13 needs 12 digits, or 13 including the check digit. /
- Barcode type = EAN-8 (7 or 8 digits): failed: EAN-8 needs 7 digits, or 8 including the check digit. /
- Barcode type = UPC-A (11 or 12 digits): failed: UPC-A needs 11 digits, or 12 including the check digit. /
- Barcode type = ITF (even number of digits): failed: ITF needs 6 to 80 digits, an even number of them. /

### Convert subtitles

- Move the times by = -34560: failed: Moving the times that far back would remove every subtitle. /
- Original encoding = UTF-16: failed: words.srt: No subtitles were found in the file. It may be damaged or in another format. /

### Add subtitles to video

- Save as = WEBM: failed: WebM can't hold this video's picture or sound without re-encoding. Save as MKV instead. /
- Move the times by = -34560: failed: Moving the times that far back would remove every subtitle. /
- Original encoding = UTF-16: failed: words.srt: No subtitles were found in the file. It may be damaged or in another format. /

### Repair PDF

- PDF password = s3cret-test: same file
