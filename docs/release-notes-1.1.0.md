## Filewirl 1.1.0

> **Status:** not released. There are no 1.1.0 installers. The published release is on the [releases page](https://github.com/RohitPulamarasetty/filewirl/releases).

### New tools

| Tool | What it does |
| --- | --- |
| Sign and add to PDF | Draw, type or upload a signature, and add text, pictures, highlights and notes. A visual signature, never a certificate one. |
| Fill PDF form | Fill text boxes, ticks and lists in a PDF form, and optionally flatten it. |
| Redact PDF | Remove what is under marked areas. Marked pages become pictures. |
| Headers and footers | Add running text, page numbers or the date to the top and bottom of pages. |
| Image watermark on PDF | Put a logo or picture on every page or a chosen range. |
| Resize PDF pages | Change pages to A4, US Letter or another size, scaling the content to suit. |
| Compress PDF to a size | Make a PDF fit a size limit, lowering picture quality if needed, or say that it cannot. |
| Add audio to video | Replace a video's sound or mix in music, without re-encoding the picture. |
| Remove media metadata | Save copies of audio and video without tags, location and other details. |
| Make barcodes | Code 128, Code 39, EAN, UPC-A, ITF, Data Matrix and PDF417 as PNG or SVG, from typed text or a list. |
| Read barcodes | Find barcodes in photos and screenshots and save their numbers or text. |
| Convert subtitles | Change SRT, VTT and ASS files, or move their timing. |
| Extract subtitles | Save a video's text subtitle tracks. Picture subtitles can't be read. |
| Add subtitles to video | Put subtitle files into MKV or WebM without re-encoding. |
| Repair PDF | Rebuild a damaged PDF and save the pages that can still be read. Lost data can't be brought back. |

### Also new

- Image size targets for AVIF, loudness normalisation, video speed, and folder totals and largest files in File information.
- Every Studio settings screen uses one shared set of controls.

### Fixed

- Merging, splitting and extracting PDF pages keep bookmarks, form fields, tags and internal links; anything still left out is listed.
- Indenting deeply nested JSON could run for minutes; archive conversion had no total size limit; a converter writing many errors could hang a job; sparse files in TAR archives were dropped.
- Wirl on Windows and Linux lost a selection made while an action was running.
