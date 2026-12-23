# Keyword map (2026-12-16)

228 queries mapped to 55 existing pages. The queries are reasoned from the app's tools and how people name those jobs; **no search volume, difficulty, ranking or click data was available, so every volume cell says "not measured"**. One page answers each intent; supporting queries are phrases for the same page, never new pages. Replace the guesses with Search Console queries once there are impressions.

Priority: P1 core job or decision page, P2 useful, P3 narrow. `website/scripts/claims-check.mjs` checks that queries are unique, that there are at least 200 and that every target exists. Terms that need a missing feature (OCR, RAR, HEIC on Windows, phone app) are only used where the page says the feature is missing.

## Content check (2026-12-17)

Every query was compared by script with the visible text of `main` on its target page (details opened, header and footer left out): each topical word, with plain synonyms, must appear. 59 queries had a missing word at first, mostly "offline", "upload" and "converter". The task-page button line, a few ledes, one FAQ answer on `/faq` and one on `/remove-photo-metadata` were changed. No page was added and no query was remapped. The words still not matched literally are answered in other words ("without" by "No upload", "page x of y" by "Page 3 of 12", "safe" by the new question, "200kb" by "200 KB"). A sample of pages (compress, resize, ZIP, QR, video, metadata, split, redaction) was also read. This shows the pages answer the queries; it says nothing about ranking.

| Query | Intent | Target | Role | Content requirement | Priority | Volume |
| --- | --- | --- | --- | --- | --- | --- |
| offline file converter | Commercial | / | primary | Say offline, free, open source; real screenshots; platforms | P1 | not measured |
| offline file tools | Commercial | / | supporting | Say offline, free, open source; real screenshots; platforms | P1 | not measured |
| free file converter desktop app | Commercial | / | supporting | Say offline, free, open source; real screenshots; platforms | P1 | not measured |
| file converter without upload | Commercial | / | supporting | Say offline, free, open source; real screenshots; platforms | P1 | not measured |
| open source file converter | Commercial | / | supporting | Say offline, free, open source; real screenshots; platforms | P1 | not measured |
| private file converter | Commercial | / | supporting | Say offline, free, open source; real screenshots; platforms | P1 | not measured |
| all in one file tools app | Commercial | / | supporting | Say offline, free, open source; real screenshots; platforms | P1 | not measured |
| filewirl features | Commercial | /features | primary | List exactly the registry tools with search | P1 | not measured |
| desktop file toolkit | Commercial | /features | supporting | List exactly the registry tools with search | P1 | not measured |
| file utility app with many tools | Commercial | /features | supporting | List exactly the registry tools with search | P1 | not measured |
| offline pdf and image tools app | Commercial | /features | supporting | List exactly the registry tools with search | P1 | not measured |
| file tools for mac windows linux | Commercial | /features | supporting | List exactly the registry tools with search | P1 | not measured |
| filewirl download | Transactional | /download | primary | Verified installers per system, requirements, first-launch warnings | P1 | not measured |
| download offline file converter | Transactional | /download | supporting | Verified installers per system, requirements, first-launch warnings | P1 | not measured |
| file converter for mac free download | Transactional | /download | supporting | Verified installers per system, requirements, first-launch warnings | P1 | not measured |
| file converter for windows 11 free | Transactional | /download | supporting | Verified installers per system, requirements, first-launch warnings | P1 | not measured |
| file converter for linux appimage | Transactional | /download | supporting | Verified installers per system, requirements, first-launch warnings | P1 | not measured |
| offline converter deb rpm | Transactional | /download | supporting | Verified installers per system, requirements, first-launch warnings | P1 | not measured |
| choose Filewirl AppImage DEB or RPM | Informational | /download | supporting | Difference between the portable AppImage and distribution packages, including WebKitGTK | P2 | not measured |
| verify Filewirl installer SHA-256 | Informational | /download | supporting | Find the release checksum for the exact filename and compare locally | P2 | not measured |
| compare offline and online file converter privacy | Commercial | /compare | supporting | Explain where each service processes inputs and how to check format support | P2 | not measured |
| find Filewirl release installer checksums | Informational | /changelog | supporting | Link to the installer and checksum for each published version | P2 | not measured |
| who made filewirl | Navigational | /about | primary | Creator and reason for the project | P3 | not measured |
| filewirl creator | Navigational | /about | supporting | Creator and reason for the project | P3 | not measured |
| filewirl open source project | Navigational | /about | supporting | Creator and reason for the project | P3 | not measured |
| does filewirl upload files | Informational | /privacy | primary | State what the app and site collect | P2 | not measured |
| filewirl privacy | Informational | /privacy | supporting | State what the app and site collect | P2 | not measured |
| private file converter no tracking | Informational | /privacy | supporting | State what the app and site collect | P2 | not measured |
| offline app no telemetry | Informational | /privacy | supporting | State what the app and site collect | P2 | not measured |
| filewirl documentation | Informational | /docs | primary | Install, first run, formats per system, troubleshooting | P2 | not measured |
| how to install filewirl | Informational | /docs | supporting | Install, first run, formats per system, troubleshooting | P2 | not measured |
| filewirl supported formats | Informational | /docs | supporting | Install, first run, formats per system, troubleshooting | P2 | not measured |
| macos cannot verify developer filewirl | Informational | /docs | supporting | Install, first run, formats per system, troubleshooting | P2 | not measured |
| windows smartscreen filewirl | Informational | /docs | supporting | Install, first run, formats per system, troubleshooting | P2 | not measured |
| filewirl linux webkitgtk | Informational | /docs | supporting | Install, first run, formats per system, troubleshooting | P2 | not measured |
| is filewirl free | Informational | /faq | primary | Direct short answers | P2 | not measured |
| is filewirl safe | Informational | /faq | supporting | Direct short answers | P2 | not measured |
| does filewirl work offline | Informational | /faq | supporting | Direct short answers | P2 | not measured |
| filewirl phone app | Informational | /faq | supporting | Direct short answers | P2 | not measured |
| is there a filewirl web version | Informational | /faq | supporting | Direct short answers | P2 | not measured |
| filewirl changelog | Informational | /changelog | primary | Published releases only | P3 | not measured |
| filewirl latest version | Informational | /changelog | supporting | Published releases only | P3 | not measured |
| filewirl release notes | Informational | /changelog | supporting | Published releases only | P3 | not measured |
| filewirl alternatives comparison | Commercial | /compare | primary | Links to every dated comparison | P2 | not measured |
| desktop vs online file converter | Commercial | /compare | supporting | Links to every dated comparison | P2 | not measured |
| offline vs online pdf tools | Commercial | /compare | supporting | Links to every dated comparison | P2 | not measured |
| ilovepdf alternative offline | Commercial | /filewirl-vs-ilovepdf | primary | Sourced limits, where iLovePDF wins | P2 | not measured |
| ilovepdf alternative free desktop | Commercial | /filewirl-vs-ilovepdf | supporting | Sourced limits, where iLovePDF wins | P2 | not measured |
| filewirl vs ilovepdf | Commercial | /filewirl-vs-ilovepdf | supporting | Sourced limits, where iLovePDF wins | P2 | not measured |
| ilovepdf for linux alternative | Commercial | /filewirl-vs-ilovepdf | supporting | Sourced limits, where iLovePDF wins | P2 | not measured |
| pdf tools like ilovepdf without upload | Commercial | /filewirl-vs-ilovepdf | supporting | Sourced limits, where iLovePDF wins | P2 | not measured |
| iloveimg alternative offline | Commercial | /filewirl-vs-iloveimg | primary | Sourced facts, where iLoveIMG wins | P2 | not measured |
| filewirl vs iloveimg | Commercial | /filewirl-vs-iloveimg | supporting | Sourced facts, where iLoveIMG wins | P2 | not measured |
| iloveimg desktop alternative | Commercial | /filewirl-vs-iloveimg | supporting | Sourced facts, where iLoveIMG wins | P2 | not measured |
| compress images without iloveimg upload | Commercial | /filewirl-vs-iloveimg | supporting | Sourced facts, where iLoveIMG wins | P2 | not measured |
| smallpdf alternative offline | Commercial | /filewirl-vs-smallpdf | primary | Sourced deletion and desktop facts | P2 | not measured |
| smallpdf alternative free | Commercial | /filewirl-vs-smallpdf | supporting | Sourced deletion and desktop facts | P2 | not measured |
| filewirl vs smallpdf | Commercial | /filewirl-vs-smallpdf | supporting | Sourced deletion and desktop facts | P2 | not measured |
| smallpdf alternative without daily limit | Commercial | /filewirl-vs-smallpdf | supporting | Sourced deletion and desktop facts | P2 | not measured |
| cloudconvert alternative offline | Commercial | /filewirl-vs-cloudconvert | primary | Sourced allowance and retention | P2 | not measured |
| filewirl vs cloudconvert | Commercial | /filewirl-vs-cloudconvert | supporting | Sourced allowance and retention | P2 | not measured |
| cloudconvert alternative desktop | Commercial | /filewirl-vs-cloudconvert | supporting | Sourced allowance and retention | P2 | not measured |
| convert files without cloudconvert limit | Commercial | /filewirl-vs-cloudconvert | supporting | Sourced allowance and retention | P2 | not measured |
| pdf24 alternative mac | Commercial | /filewirl-vs-pdf24 | primary | Admit OCR and Windows strengths | P2 | not measured |
| pdf24 alternative linux | Commercial | /filewirl-vs-pdf24 | supporting | Admit OCR and Windows strengths | P2 | not measured |
| filewirl vs pdf24 | Commercial | /filewirl-vs-pdf24 | supporting | Admit OCR and Windows strengths | P2 | not measured |
| pdf24 creator alternative | Commercial | /filewirl-vs-pdf24 | supporting | Admit OCR and Windows strengths | P2 | not measured |
| freeconvert alternative offline | Commercial | /filewirl-vs-freeconvert | primary | Sourced minutes, limits, retention | P2 | not measured |
| filewirl vs freeconvert | Commercial | /filewirl-vs-freeconvert | supporting | Sourced minutes, limits, retention | P2 | not measured |
| freeconvert alternative no minute limit | Commercial | /filewirl-vs-freeconvert | supporting | Sourced minutes, limits, retention | P2 | not measured |
| large file converter without upload | Commercial | /filewirl-vs-freeconvert | supporting | Sourced minutes, limits, retention | P2 | not measured |
| offline alternatives to online file converters | Commercial | /offline-file-converters | primary | Neutral list with what each is best at | P1 | not measured |
| best free offline file converter | Commercial | /offline-file-converters | supporting | Neutral list with what each is best at | P1 | not measured |
| open source alternatives to online converters | Commercial | /offline-file-converters | supporting | Neutral list with what each is best at | P1 | not measured |
| convert files without internet | Commercial | /offline-file-converters | supporting | Neutral list with what each is best at | P1 | not measured |
| desktop converter instead of website | Commercial | /offline-file-converters | supporting | Neutral list with what each is best at | P1 | not measured |
| compress images offline | Transactional | /compress-images | primary | Steps, formats, size limit, FAQ | P1 | not measured |
| compress jpeg without losing much quality | Transactional | /compress-images | supporting | Steps, formats, size limit, FAQ | P1 | not measured |
| reduce jpg size without upload | Transactional | /compress-images | supporting | Steps, formats, size limit, FAQ | P1 | not measured |
| compress png offline | Transactional | /compress-images | supporting | Steps, formats, size limit, FAQ | P1 | not measured |
| compress image to 200kb offline | Transactional | /compress-images | supporting | Steps, formats, size limit, FAQ | P1 | not measured |
| batch image compressor | Transactional | /compress-images | supporting | Steps, formats, size limit, FAQ | P1 | not measured |
| offline image converter | Transactional | /convert-images | primary | Input and output formats | P1 | not measured |
| jpg to png offline | Transactional | /convert-images | supporting | Input and output formats | P1 | not measured |
| png to webp converter desktop | Transactional | /convert-images | supporting | Input and output formats | P1 | not measured |
| tiff to jpg offline | Transactional | /convert-images | supporting | Input and output formats | P1 | not measured |
| avif converter desktop | Transactional | /convert-images | supporting | Input and output formats | P1 | not measured |
| heic to jpg mac | Transactional | /heic-to-jpg | primary | Say which systems open HEIC | P1 | not measured |
| convert iphone photos to jpg on mac | Transactional | /heic-to-jpg | supporting | Say which systems open HEIC | P1 | not measured |
| heic to png mac | Transactional | /heic-to-jpg | supporting | Say which systems open HEIC | P1 | not measured |
| batch heic converter mac | Transactional | /heic-to-jpg | supporting | Say which systems open HEIC | P1 | not measured |
| heic to jpg without upload | Transactional | /heic-to-jpg | supporting | Say which systems open HEIC | P1 | not measured |
| batch image resizer | Transactional | /resize-images | primary | Resize methods and limits | P2 | not measured |
| resize photos offline | Transactional | /resize-images | supporting | Resize methods and limits | P2 | not measured |
| change image dimensions | Transactional | /resize-images | supporting | Resize methods and limits | P2 | not measured |
| resize many photos at once | Transactional | /resize-images | supporting | Resize methods and limits | P2 | not measured |
| remove exif data from photos | Transactional | /remove-photo-metadata | primary | What is removed and kept | P1 | not measured |
| remove gps from photo offline | Transactional | /remove-photo-metadata | supporting | What is removed and kept | P1 | not measured |
| strip photo metadata | Transactional | /remove-photo-metadata | supporting | What is removed and kept | P1 | not measured |
| remove location from iphone photo on computer | Transactional | /remove-photo-metadata | supporting | What is removed and kept | P1 | not measured |
| jpg to pdf offline | Transactional | /images-to-pdf | primary | Page setup and order | P1 | not measured |
| combine images into one pdf | Transactional | /images-to-pdf | supporting | Page setup and order | P1 | not measured |
| photos to pdf desktop | Transactional | /images-to-pdf | supporting | Page setup and order | P1 | not measured |
| png to pdf without upload | Transactional | /images-to-pdf | supporting | Page setup and order | P1 | not measured |
| merge pdf offline | Transactional | /merge-pdf | primary | Order, limits, password note | P1 | not measured |
| merge pdf with password protected files | Transactional | /merge-pdf | supporting | Order, limits, password note | P1 | not measured |
| combine pdf files without upload | Transactional | /merge-pdf | supporting | Order, limits, password note | P1 | not measured |
| join pdfs on mac free | Transactional | /merge-pdf | supporting | Order, limits, password note | P1 | not measured |
| merge pdf no page limit | Transactional | /merge-pdf | supporting | Order, limits, password note | P1 | not measured |
| split pdf offline | Transactional | /split-pdf | primary | Split modes and ranges | P1 | not measured |
| extract pages from pdf free | Transactional | /split-pdf | supporting | Split modes and ranges | P1 | not measured |
| pdf page extractor desktop | Transactional | /split-pdf | supporting | Split modes and ranges | P1 | not measured |
| split pdf into single pages | Transactional | /split-pdf | supporting | Split modes and ranges | P1 | not measured |
| compress pdf offline | Transactional | /compress-pdf | primary | Levels, what may not shrink | P1 | not measured |
| reduce pdf size without upload | Transactional | /compress-pdf | supporting | Levels, what may not shrink | P1 | not measured |
| shrink pdf for email | Transactional | /compress-pdf | supporting | Levels, what may not shrink | P1 | not measured |
| compress scanned pdf | Transactional | /compress-pdf | supporting | Levels, what may not shrink | P1 | not measured |
| pdf to jpg offline | Transactional | /pdf-to-jpg | primary | DPI choices | P2 | not measured |
| pdf to png converter desktop | Transactional | /pdf-to-jpg | supporting | DPI choices | P2 | not measured |
| pdf to jpg 300 dpi | Transactional | /pdf-to-jpg | supporting | DPI choices | P2 | not measured |
| save pdf pages as images | Transactional | /pdf-to-jpg | supporting | DPI choices | P2 | not measured |
| password protect pdf offline | Transactional | /protect-pdf | primary | AES-256 and password rules | P2 | not measured |
| encrypt pdf without upload | Transactional | /protect-pdf | supporting | AES-256 and password rules | P2 | not measured |
| aes 256 pdf password | Transactional | /protect-pdf | supporting | AES-256 and password rules | P2 | not measured |
| lock a pdf on mac | Transactional | /protect-pdf | supporting | AES-256 and password rules | P2 | not measured |
| remove pdf password offline | Transactional | /unlock-pdf | primary | Needs current password | P2 | not measured |
| unlock pdf with known password | Transactional | /unlock-pdf | supporting | Needs current password | P2 | not measured |
| decrypt pdf desktop | Transactional | /unlock-pdf | supporting | Needs current password | P2 | not measured |
| rearrange pdf pages offline | Transactional | /organize-pdf | primary | Thumbnails, rotate, delete | P2 | not measured |
| delete pages from pdf free | Transactional | /organize-pdf | supporting | Thumbnails, rotate, delete | P2 | not measured |
| rotate pdf pages | Transactional | /organize-pdf | supporting | Thumbnails, rotate, delete | P2 | not measured |
| reorder pdf pages desktop | Transactional | /organize-pdf | supporting | Thumbnails, rotate, delete | P2 | not measured |
| pdf to text offline | Transactional | /pdf-to-text | primary | No OCR; formats | P2 | not measured |
| extract text from pdf | Transactional | /pdf-to-text | supporting | No OCR; formats | P2 | not measured |
| pdf to markdown converter | Transactional | /pdf-to-text | supporting | No OCR; formats | P2 | not measured |
| pdf to json text | Transactional | /pdf-to-text | supporting | No OCR; formats | P2 | not measured |
| watermark pdf offline | Transactional | /watermark-pdf | primary | Text watermark options | P3 | not measured |
| add draft stamp to pdf | Transactional | /watermark-pdf | supporting | Text watermark options | P3 | not measured |
| confidential watermark pdf | Transactional | /watermark-pdf | supporting | Text watermark options | P3 | not measured |
| add page numbers to pdf offline | Transactional | /add-pdf-page-numbers | primary | Positions and start number | P3 | not measured |
| number pdf pages free | Transactional | /add-pdf-page-numbers | supporting | Positions and start number | P3 | not measured |
| page x of y pdf | Transactional | /add-pdf-page-numbers | supporting | Positions and start number | P3 | not measured |
| blur faces in photo offline | Transactional | /blur-and-redact-photos | primary | Manual selection; permanent | P2 | not measured |
| pixelate number plate | Transactional | /blur-and-redact-photos | supporting | Manual selection; permanent | P2 | not measured |
| redact screenshot | Transactional | /blur-and-redact-photos | supporting | Manual selection; permanent | P2 | not measured |
| black out text in image | Transactional | /blur-and-redact-photos | supporting | Manual selection; permanent | P2 | not measured |
| batch watermark photos | Transactional | /watermark-photos | primary | Text or logo, batch | P3 | not measured |
| add logo to photos offline | Transactional | /watermark-photos | supporting | Text or logo, batch | P3 | not measured |
| watermark images free desktop | Transactional | /watermark-photos | supporting | Text or logo, batch | P3 | not measured |
| crop photos offline | Transactional | /crop-images | primary | Ratios and pixels | P3 | not measured |
| crop image to 16:9 | Transactional | /crop-images | supporting | Ratios and pixels | P3 | not measured |
| batch crop images | Transactional | /crop-images | supporting | Ratios and pixels | P3 | not measured |
| png to ico converter offline | Transactional | /png-to-ico | primary | Sizes in the ICO | P3 | not measured |
| make favicon ico file | Transactional | /png-to-ico | supporting | Sizes in the ICO | P3 | not measured |
| windows icon from png | Transactional | /png-to-ico | supporting | Sizes in the ICO | P3 | not measured |
| offline document converter | Transactional | /convert-documents | primary | Text conversion, not layout | P1 | not measured |
| combine word documents into one pdf | Transactional | /convert-documents | supporting | Text conversion, not layout | P1 | not measured |
| docx to pdf without office | Transactional | /convert-documents | supporting | Text conversion, not layout | P1 | not measured |
| markdown to docx converter | Transactional | /convert-documents | supporting | Text conversion, not layout | P1 | not measured |
| rtf to docx | Transactional | /convert-documents | supporting | Text conversion, not layout | P1 | not measured |
| word to pdf offline free | Transactional | /convert-documents | supporting | Text conversion, not layout | P1 | not measured |
| epub to pdf offline | Transactional | /epub-converter | primary | DRM refused | P3 | not measured |
| epub to docx | Transactional | /epub-converter | supporting | DRM refused | P3 | not measured |
| epub to markdown | Transactional | /epub-converter | supporting | DRM refused | P3 | not measured |
| convert ebook to text | Transactional | /epub-converter | supporting | DRM refused | P3 | not measured |
| pptx to text with speaker notes | Transactional | /convert-presentations | primary | Text and notes, not slide render | P3 | not measured |
| extract speaker notes from powerpoint | Transactional | /convert-presentations | supporting | Text and notes, not slide render | P3 | not measured |
| pptx to word offline | Transactional | /convert-presentations | supporting | Text and notes, not slide render | P3 | not measured |
| excel to csv offline | Transactional | /excel-and-csv | primary | Formats, CSV tools | P2 | not measured |
| csv to xlsx converter | Transactional | /excel-and-csv | supporting | Formats, CSV tools | P2 | not measured |
| merge csv files offline | Transactional | /excel-and-csv | supporting | Formats, CSV tools | P2 | not measured |
| split large csv | Transactional | /excel-and-csv | supporting | Formats, CSV tools | P2 | not measured |
| remove duplicate rows csv | Transactional | /excel-and-csv | supporting | Formats, CSV tools | P2 | not measured |
| json to yaml offline | Transactional | /json-yaml-converter | primary | Data formats | P3 | not measured |
| yaml to json converter desktop | Transactional | /json-yaml-converter | supporting | Data formats | P3 | not measured |
| toml to json | Transactional | /json-yaml-converter | supporting | Data formats | P3 | not measured |
| xml to json without upload | Transactional | /json-yaml-converter | supporting | Data formats | P3 | not measured |
| offline video converter | Transactional | /video-converter | primary | Per-system codec limits | P2 | not measured |
| trim video without internet | Transactional | /video-converter | supporting | Per-system codec limits | P2 | not measured |
| compress video on mac free | Transactional | /video-converter | supporting | Per-system codec limits | P2 | not measured |
| webm converter desktop | Transactional | /video-converter | supporting | Per-system codec limits | P2 | not measured |
| mkv to webm | Transactional | /video-converter | supporting | Per-system codec limits | P2 | not measured |
| make gif from video offline | Transactional | /video-converter | supporting | Per-system codec limits | P2 | not measured |
| offline audio converter | Transactional | /audio-converter | primary | Per-system formats | P2 | not measured |
| change audio volume and speed | Transactional | /audio-converter | supporting | Per-system formats | P2 | not measured |
| wav to mp3 offline | Transactional | /audio-converter | supporting | Per-system formats | P2 | not measured |
| flac to mp3 desktop | Transactional | /audio-converter | supporting | Per-system formats | P2 | not measured |
| m4a to mp3 converter | Transactional | /audio-converter | supporting | Per-system formats | P2 | not measured |
| join audio files free | Transactional | /audio-converter | supporting | Per-system formats | P2 | not measured |
| extract audio from video offline | Transactional | /extract-audio-from-video | primary | Outputs per system | P2 | not measured |
| mp4 to mp3 desktop converter | Transactional | /extract-audio-from-video | supporting | Outputs per system | P2 | not measured |
| save soundtrack from video | Transactional | /extract-audio-from-video | supporting | Outputs per system | P2 | not measured |
| video to wav | Transactional | /extract-audio-from-video | supporting | Outputs per system | P2 | not measured |
| create password protected zip | Transactional | /zip-and-7z | primary | AES-256, repack | P2 | not measured |
| check if a zip file is damaged | Transactional | /zip-and-7z | supporting | AES-256, repack | P2 | not measured |
| open 7z files free | Transactional | /zip-and-7z | supporting | AES-256, repack | P2 | not measured |
| zip to 7z converter | Transactional | /zip-and-7z | supporting | AES-256, repack | P2 | not measured |
| extract tar gz on windows | Transactional | /zip-and-7z | supporting | AES-256, repack | P2 | not measured |
| offline qr code generator | Transactional | /qr-code-generator | primary | PNG and SVG, reading | P3 | not measured |
| qr code from text list | Transactional | /qr-code-generator | supporting | PNG and SVG, reading | P3 | not measured |
| read qr code from image | Transactional | /qr-code-generator | supporting | PNG and SVG, reading | P3 | not measured |
| verify sha256 checksum | Transactional | /verify-file-checksum | primary | Algorithms and lists | P3 | not measured |
| check file hash on mac | Transactional | /verify-file-checksum | supporting | Algorithms and lists | P3 | not measured |
| sha256sums verify tool | Transactional | /verify-file-checksum | supporting | Algorithms and lists | P3 | not measured |
| find duplicate files offline | Transactional | /find-duplicate-files | primary | Never deletes | P3 | not measured |
| find similar photos | Transactional | /find-duplicate-files | supporting | Never deletes | P3 | not measured |
| duplicate file report csv | Transactional | /find-duplicate-files | supporting | Never deletes | P3 | not measured |
| batch rename files | Transactional | /batch-rename-files | primary | Preview and patterns | P3 | not measured |
| rename photos with numbers | Transactional | /batch-rename-files | supporting | Preview and patterns | P3 | not measured |
| find and replace in file names | Transactional | /batch-rename-files | supporting | Preview and patterns | P3 | not measured |
| sign pdf offline | Transactional | /sign-pdf | primary | Visual signature only; say so | P2 | not measured |
| add signature to pdf without uploading | Transactional | /sign-pdf | supporting | Visual signature only; say so | P2 | not measured |
| draw signature on pdf free | Transactional | /sign-pdf | supporting | Visual signature only; say so | P2 | not measured |
| fill pdf form offline | Transactional | /fill-pdf-form | primary | AcroForm only; flatten | P2 | not measured |
| fill pdf form without uploading | Transactional | /fill-pdf-form | supporting | AcroForm only; flatten | P2 | not measured |
| flatten filled pdf form | Transactional | /fill-pdf-form | supporting | AcroForm only; flatten | P2 | not measured |
| redact pdf offline | Transactional | /redact-pdf | primary | Removal and its limits | P2 | not measured |
| black out text in pdf permanently | Transactional | /redact-pdf | supporting | Removal and its limits | P2 | not measured |
| redact pdf without uploading | Transactional | /redact-pdf | supporting | Removal and its limits | P2 | not measured |
| repair damaged pdf offline | Transactional | /repair-pdf | primary | What cannot be recovered | P2 | not measured |
| fix pdf that will not open | Transactional | /repair-pdf | supporting | What cannot be recovered | P2 | not measured |
| recover pages from corrupted pdf | Transactional | /repair-pdf | supporting | What cannot be recovered | P2 | not measured |
| offline barcode generator | Transactional | /barcode-generator | primary | Kinds and limits | P2 | not measured |
| ean 13 barcode maker free | Transactional | /barcode-generator | supporting | Kinds and limits | P2 | not measured |
| read barcode from image offline | Transactional | /barcode-generator | supporting | Kinds and limits | P2 | not measured |
| convert srt to vtt offline | Transactional | /subtitle-tools | primary | Formats and limits | P2 | not measured |
| extract subtitles from video | Transactional | /subtitle-tools | supporting | Formats and limits | P2 | not measured |
| add subtitles to mkv without re-encoding | Transactional | /subtitle-tools | supporting | Formats and limits | P2 | not measured |
