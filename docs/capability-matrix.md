# Formats and limits

What each group of tools reads and writes, and what it leaves out. Every tool also has a page with its settings at [filewirl.app/features](https://filewirl.app/features), and `filewirl tool --list` prints the ids and formats from the engine.

The published release is 1.2.0.

## Images

Reads JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, SVG, AVIF, JPEG XL, JPEG 2000 and HEIC. Writes JPEG, PNG, WebP, TIFF, BMP, ICO, GIF, AVIF, JPEG XL and HEIC.

- HEIC uses your system's codec; see [platforms](platforms.md).
- Tools for still pictures use the first frame of a moving picture and the first page of a TIFF, and the result says so. Animated GIFs have their own tools: Extract GIF frames and Edit a GIF.
- An ICO file opens at its largest size.
- Pictures are processed as 8-bit. HDR pictures are fitted to a standard screen, and print (CMYK) and Lab pictures become sRGB.
- GIF output has at most 256 colours and no partial transparency. JPEG has no transparency, so you pick a background.
- JPEG XL is written without loss.
- SVG scripts never run, and an SVG that needs other files is refused. Characters missing from the bundled fonts use fonts installed on your computer. Text watermarks do the same, so they can look slightly different on another computer.
- Limits follow the computer's memory: 268 megapixels and 2 GB per file with 4 GB of memory, 536 megapixels and 4 GB with 8 GB, and more above that. 65,535 pixels on a side. An SVG is drawn at up to 100 megapixels, and a GIF's canvas can have 200.

Camera RAW, background removal and upscaling are not supported.

## PDF

Merge, organise, split, extract, rotate, crop, resize, compress, sign, fill, redact, number, watermark, headers and footers, protect, unlock, repair, properties, pages per sheet, pages to images, images to PDF, and text out.

- A signature is a picture or typed name. It is not a certificate and doesn't prove who signed.
- Redaction turns each marked page into a picture. Check the saved file before you share it.
- Crop hides the margins without deleting what is in them.
- Extracted text follows the order in the file, so columns and tables may come out mixed. A line that mixes Arabic or Hebrew with other text may come out in another word order.
- Read text in scans uses your system's recogniser and its languages. It is good with clean print and poor with handwriting. The Linux packages include Tesseract for English; install your distribution's for more languages.
- Pages per sheet doesn't carry over links, bookmarks or form fields.
- Repair saves the pages that can still be read. It can't bring back lost data.
- Limits: 1 GB per file with 4 GB of memory, 2 GB with 8 GB, 4 GB with 16 GB. At least 4 GB per job. 50,000 pages.

Editing existing text, certificate signatures, PDF/A and PDF to Excel are not supported.

## Documents and slides

Reads DOCX, DOCM, ODT, RTF, Markdown, HTML, text, EPUB, PPTX, PPTM, ODP and the text of PDFs. Writes PDF, DOCX, ODT, HTML, Markdown, RTF and text.

- Conversions keep structure: headings, lists, tables, links and pictures. They don't reproduce the exact layout, fonts, headers, comments, charts or tracked changes. The result names what was left out.
- Slides become text with their titles and notes, not pictures of the slides.
- PDF text in other scripts uses fonts installed on your computer. A character without a font becomes "?" and the result says so.
- E-books with DRM are refused.

Legacy `.doc` and `.ppt`, Keynote and Pages files are not supported.

## Spreadsheets

Reads XLSX, XLSM, XLSB, XLS, ODS, CSV, TSV, JSON, YAML, TOML and XML. Writes XLSX, CSV, TSV, JSON, HTML, Markdown, PDF, DOCX, ODT and text.

- Formulas are saved as their last calculated value. Charts, formatting and macros are left out.
- Long numbers and numbers with leading zeros stay text.
- When saving CSV from Edit a table, cells that a spreadsheet would run as a formula get an apostrophe. You can turn this off.
- Limits: 20 million cells or 256 MB of text.

## Data and text

Converts between JSON, JSON Lines, YAML, TOML, XML, CSV and TSV, formats or minifies them, fixes text encodings, and encodes or decodes Base64. TOML has no empty value, so nulls are left out with a note.

## Archives

Creates ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2 and TAR.XZ, and also opens single GZ, BZ2 and XZ files.

- Passwords use AES-256 for ZIP and 7Z. ZIP file names stay readable; 7Z hides them.
- Links and device files are skipped when extracting.
- RAR is not supported because its licence isn't open source. 7Z files made with Zstandard, Brotli or LZ4 can't be read, and neither can ZIP files made with Zstandard.
- ZIP files packed with Deflate, Deflate64, BZIP2, LZMA, XZ or PPMd open. New ones use Deflate.

## Audio and video

Reads MP3, M4A, AAC, WAV, FLAC, OGG, AIFF, CAF, MP4, MOV, M4V, 3GP, MKV, WebM and AVI. Writes WAV, FLAC, MP3, Opus, M4A, ALAC, AAC, AIFF, CAF, MP4, MOV, M4V, WebM, MKV and GIF.

- MP4, MOV and M4A depend on your system. [Media formats](media-formats.md) explains when you need FFmpeg.
- Subtitles can be converted, extracted and added as tracks in SRT, VTT and ASS. They can't be burned into the picture, and picture subtitles can't be turned into text.
- Splitting and joining re-encode. Removing sound, adding sound and editing tags don't.
- An audio or video file can be split into at most 5,000 parts.
- Windows' AAC encoder starts at 96 kbps, and on older versions ends at 192. Only the bitrates it has are offered. A job that asks for another gets the nearest, and the result says so. In mono every version ends at 192. It writes one or two channels at 44.1 or 48 kHz, so Studio offers those two rates there, and a recording with another rate is saved at the nearer one with a note.
- HE-AAC is read by macOS, Windows or an installed FFmpeg. Where none can read all of it, the file is refused with the reason: on Linux without FFmpeg, and on a Mac for sound inside MKV or WebM.

## Files

Checksums (SHA-256, SHA-512, SHA-1, MD5), checksum lists, duplicates, compare, rename, file information, split and join, QR codes and barcodes. Find duplicates never deletes anything. Codes need a sharp, straight picture to be read.
