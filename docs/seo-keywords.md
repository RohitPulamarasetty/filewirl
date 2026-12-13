# Search intent and keyword plan

How the website's task pages were chosen and what each is meant to answer. This is
a content plan, not a ranking report.

## What this is based on, and what it is not

- **Source of the terms.** The 72 tools in `apps/studio/src/toolRegistry.json`, the task
  vocabulary already in the Studio search index (`crates/core/src/tools.rs`), and the way
  people name the same jobs in everyday words ("merge pdf offline", "heic to jpg
  without upload"). The intents below are reasoned from that, not measured.
- **No volume or difficulty numbers.** No keyword tool, Search Console property or
  analytics data was available when this was written, so nothing here claims a search
  volume, a ranking or a click-through rate. When the `filewirl.app` Search Console
  property exists (see `docs/domain-migration.md`), replace the *intent* guesses with
  its Performance report: queries, impressions and the page each one lands on.
- **One page per job.** Each page answers one task with one primary phrase. Related
  phrases are secondary terms on the same page; they do not get pages of their own.
- **Claims follow the code.** Every number and format on a page was checked against the
  engine, the Studio interface or `docs/capability-matrix.md`. A phrase that would
  require a feature Filewirl lacks (OCR, face detection, RAR, HEIC on Windows) is not
  used, and the page says what is missing.

## Positioning shared by every page

Two things set Filewirl apart from the websites that dominate these searches, and each
page uses the one that fits its task:

1. **Offline processing** (files are never uploaded). Strongest where the file is
   private: password-protected PDFs, photos with GPS data, contracts, configuration files,
   QR codes for Wi-Fi.
2. **No limits sold back to you** (free, open source, no account, no watermark). Strongest
   where online tools cap pages, sizes or batches: merge, split, compress, batch rename.

## Tool families, intents and pages

`Primary` is the phrase the page title and heading are written for. `Secondary` terms
appear naturally in the text. `Long-tail` are questions the page answers in its
questions section (which is also its FAQ markup).

### Images

| Tool(s) | Page | Primary | Secondary | Long-tail |
| --- | --- | --- | --- | --- |
| Convert images | `/convert-images` | offline image converter | jpg to png, png to webp, tiff to jpg, avif converter | convert images without uploading; can svg be turned into png |
| Convert (HEIC) | `/heic-to-jpg` | heic to jpg mac | convert iphone photos to jpg, heic to png | heic to jpg without upload; heic to jpg on windows (answered: not supported) |
| Compress, target size | `/compress-images` | compress images offline | reduce jpg size, compress png, image under 200 kb | compress image to exact size without uploading |
| Resize | `/resize-images` | batch image resizer | resize photos, change image dimensions | resize many photos at once |
| Crop | `/crop-images` | crop photos offline | crop image to 16:9, crop to square, batch crop | crop image to exact pixels |
| Metadata | `/remove-photo-metadata` | remove exif data from photos | remove gps from photo, strip photo metadata | how to remove location from a photo offline |
| Blur and redact | `/blur-and-redact-photos` | blur faces in photo offline | pixelate number plate, redact screenshot, hide text in image | is blurring reversible; automatic face detection (answered: not offered) |
| Watermark | `/watermark-photos` | batch watermark photos | add logo to photos, text watermark on images | add watermark to many photos at once |
| Create icons | `/png-to-ico` | png to ico converter | make favicon, windows icon from png | favicon sizes in an ico file |
| Images to PDF | `/images-to-pdf` | jpg to pdf offline | combine images into one pdf, photos to pdf | put several pictures on one pdf page |

### PDF

| Tool(s) | Page | Primary | Secondary | Long-tail |
| --- | --- | --- | --- | --- |
| Merge | `/merge-pdf` | merge pdf offline | combine pdf files, join pdfs | merge pdf without upload or page limit |
| Split, extract | `/split-pdf` | split pdf offline | extract pages from pdf, pdf page extractor | split pdf into single pages |
| Compress | `/compress-pdf` | compress pdf offline | reduce pdf size, shrink pdf for email | compress pdf without uploading |
| PDF to images | `/pdf-to-jpg` | pdf to jpg offline | pdf to png, convert pdf pages to images | pdf to jpg 300 dpi |
| Protect | `/protect-pdf` | password protect pdf offline | encrypt pdf, aes-256 pdf | add pdf password without uploading |
| Unlock | `/unlock-pdf` | remove pdf password | unlock pdf, decrypt pdf | remove password from pdf offline; forgot pdf password (answered: cannot help) |
| Organise, rotate | `/organize-pdf` | rearrange pdf pages | delete pages from pdf, rotate pdf pages, reorder pdf | remove a blank page from a pdf; duplicate a pdf page |
| Page numbers | `/add-pdf-page-numbers` | add page numbers to pdf | number pdf pages, page x of y, skip cover page | start page numbers at a different number |
| Watermark | `/watermark-pdf` | watermark pdf | add draft watermark to pdf, confidential stamp | watermark only some pages |
| PDF text | `/pdf-to-text` | pdf to text offline | extract text from pdf, pdf to markdown, pdf to json | extract text from scanned pdf (answered: needs OCR, not offered) |

### Documents and data

| Tool(s) | Page | Primary | Secondary | Long-tail |
| --- | --- | --- | --- | --- |
| Convert documents | `/convert-documents` | offline document converter | docx to pdf, markdown to docx, rtf to docx | convert word to pdf without office |
| E-books | `/epub-converter` | epub to pdf | epub to docx, epub to text, epub to markdown | convert epub to pdf offline; drm epub (answered: refused) |
| Presentations | `/convert-presentations` | pptx to pdf, text and notes | powerpoint to word, speaker notes to text | extract speaker notes from pptx |
| Spreadsheets, CSV | `/excel-and-csv` | excel to csv offline | csv to xlsx, merge csv files, split large csv | clean csv duplicates |
| Data files | `/json-yaml-converter` | json to yaml offline | yaml to json, toml to json, xml to json, minify json | convert config file without uploading it |

### Audio, video and archives

| Tool(s) | Page | Primary | Secondary | Long-tail |
| --- | --- | --- | --- | --- |
| Convert video | `/video-converter` | video converter offline | compress video, trim video, video to gif | convert iphone video on windows (answered: not supported) |
| Convert audio | `/audio-converter` | audio converter offline | wav to mp3, flac to mp3, trim audio, join audio | edit mp3 tags offline |
| Video to audio | `/extract-audio-from-video` | extract audio from video | mp4 to mp3, video to wav, save soundtrack | extract audio from mp4 without uploading |
| Archives | `/zip-and-7z` | create zip and 7z offline | password protect zip, extract 7z, test zip | open rar (answered: not supported) |

### Files and utilities

| Tool(s) | Page | Primary | Secondary | Long-tail |
| --- | --- | --- | --- | --- |
| QR codes | `/qr-code-generator` | offline qr code generator | qr code png svg, bulk qr codes, read qr from image | make qr codes from a list; wifi qr code without a website |
| Checksums | `/verify-file-checksum` | verify file checksum sha256 | check sha256 of download, sha256sums, md5 checksum | how to verify a download checksum offline |
| Duplicates | `/find-duplicate-files` | find duplicate files | find similar photos, duplicate photo finder | find duplicates without deleting anything |
| Rename | `/batch-rename-files` | batch rename files | rename files with numbers, bulk rename photos | bulk rename with a preview |

## Tools with no page of their own yet

These tools work and are on `/features`, but no task page is written, so their
intents are not served yet. Ordered by the likely value of a page:

| Tool | Intent to serve | Why it is not done |
| --- | --- | --- |
| Rotate and flip images | rotate image offline | Low differentiation; the browser and the OS do it. |
| Combine images, Split image | make a photo collage, contact sheet, split image into tiles | Needs layout screenshots to be useful. |
| Extract GIF frames, Edit a GIF, Video to pictures | gif to frames, resize gif, video to jpg frames | Depends on media-engine limits that differ by system; write after the engine settles. |
| Split a file, Join file parts | split large file for email | Small audience; a short page is enough. |
| Base64, Fix text encoding | base64 encode a file, fix garbled text | Developer audience, partly covered by the data converter page. |
| Compare files, File information | compare two files, check file type | Low demand compared with the pages above. |
| Crop PDF, PDF properties | crop pdf margins, edit pdf metadata | Merge into a "PDF tools" page only if Search Console shows demand. |
| Extract embedded media | extract images from pdf or docx | Verify the Studio flow on real files first. |
| Edit a table (columns, filters, sort) | filter csv, rename columns | Covered in part by the CSV page. |
| Convert archives, Check an archive | tar.gz to zip | Covered by `/zip-and-7z`. |

Candidates that should **not** be written until the product supports them:
OCR (scanned PDF to text), "PDF to Word" with layout, RAR, HEIC on Windows, MP4 (H.264)
conversion on Windows or Linux, automatic face blurring. Pages for these would invite
searches Filewirl cannot satisfy.

## Page standards

Enforced by `scripts/check-site-discovery.mjs` and `scripts/check-seo.mjs`:

- Title 25–65 characters, description 100–160, each unique. The title carries the primary
  phrase; the description states what the page does and that it is offline.
- One `h1`; headings do not skip levels; steps, facts, details and questions on every
  task page; at least 150 words and no sentence repeated from another page.
- Canonical, Open Graph and Twitter tags generated by `website/scripts/prepare-site.mjs`.
  JSON-LD: `WebSite`, `SoftwareApplication`, `WebPage`, `BreadcrumbList`, and on task pages
  `HowTo` and `FAQPage`, built from the same data as the visible steps and questions.
  No ratings, reviews or prices other than the free offer.
- Linked from `/features`, at least two other task pages, the sitemap and `llms.txt`.

## Measuring it

1. Add the `filewirl.app` Domain property in Search Console and submit `sitemap.xml`.
2. After a few weeks, export queries per page. A page earning impressions for a phrase it
   does not mention is a prompt to answer that phrase in its questions, not to repeat it.
3. Pages with impressions but few clicks need a clearer title or description. Pages with
   none after a quarter either need links or do not match real demand.
4. Re-run the "no page yet" table against the same report before writing more pages.
