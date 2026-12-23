# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/) once Filewirl leaves preview.

## [Unreleased]

The published release is 0.8.0. Builds of this source are 0.9.0 release candidates until it is published.

### Added
- **Read text in scans**: turns scanned PDFs, photos and screenshots into a searchable PDF, plain text, Markdown, Word or JSON with the place of each line. It uses the recogniser of the computer it runs on (Vision on macOS, Windows' own on Windows, an installed Tesseract on Linux), works offline, and says what to add when there is none. Pages that already have text are kept as they are.
- **Pages per sheet**: puts 2, 4, 6, 8, 9 or 16 PDF pages on each A4, A3 or Letter sheet, or lays them out as a booklet to print and fold. Text stays text.
- Photos with their own colour profile, such as those from phones and cameras, can be saved as AVIF, HEIC, GIF, BMP, JXL and ICO. Their colours are converted to sRGB, and the app says so. They were refused before.

### Fixed
- Joining videos into MP4 on a Mac without FFmpeg works from Studio. It sent a quality setting that Apple's converter doesn't take, and was refused.
- A preview that is still loading no longer stops a save or shows up as its error.
- Notifications count down only while the window is in view, and Reset clears every setting of a tool.
- When a setting makes a result impossible, such as margins that leave nothing of a page or parts larger than the file, the reason is shown beside the main button before anything runs.
- The buttons on PDF page tiles are always visible on touch screens.
- WebP quality works in Combine images and Split image. It was ignored, and every WebP was saved without loss; now only 100% is.
- A video crop larger than the picture is refused with the reason. It was reported as a damaged file.
- Choosing a custom video bitrate starts from 4,000 kbps instead of an empty field that kept Save off.
- Copying a checksum says when it is done, or that it couldn't be copied.
- A list opened with the mouse on a Mac answers the arrow keys, Return, Escape and typed letters. WebKit gives a clicked button no focus, so they did nothing.
- A tool that was used earlier no longer shows "Finished" for work done in another tool.
- A "Working on" notice that was closed stays closed. In file tools the next progress message brought it back. The result is still announced.
- Wirl's messages and its Resize, Compress and Crop windows stay in view on a Mac with Stage Manager when another app comes forward.
- Home and History call a result smaller only where making files smaller is the point, not for text taken out of a scan.

### Changed
- Read text in scans and the QR and barcode readers show the chosen picture, and pictures appear small in the file list of every file tool.
- Studio opens where it was and as large as it was, unless that display is no longer connected.
- Read text in scans says when the system is preparing its recogniser, which can take a while the first time.
- Settings and History stay open to visit while files are worked on. The notice shows the progress, takes you back to the tool, and says when the work is finished; other tools say they open when it is.
- Combine images and Split image have Reset at the top of their settings, like every other tool, and it resets the arrangement too.
- The open file list has one scroller. Its toolbar, notes and document details stay put, the last file can always be scrolled fully into view, and the main action keeps its place, down to the smallest window.
- Notes under the file list share one line, and picture tiles are shorter, so names and sizes show without scrolling. The "Turn an image" row scrolls sideways when there are many pictures.
- Tool cards show their whole description, icons are centred in every card, and page headings, file chips and search line up.
- Home's light theme is softer, and the tool menu in the top bar no longer touches the category beside it.

## [0.8.0] - 2026-12-23

Everything below is new since 0.7.0. The [release notes](docs/release-notes-0.8.0.md) describe it for users.

Until it is published, builds made from this source are release candidates (`FILEWIRL_RELEASE=0.8.0-rc.N`).

### Added in 0.8.0
- A quiet, optional "Buy me a coffee" note on Home, only after something has been saved and at most every three days, with "Not now" and "Don't show again"; support links (Buy Me a Coffee and GitHub Sponsors) in Settings, About and on the website, and a switch in Settings for the note.

- Merging or cleaning an empty CSV is refused instead of writing an empty result.

### Installers
- macOS: this release is not notarized by Apple, so macOS stops it the first time it is opened; the disk image and the release page say so. The build can sign with a Developer ID, notarize and staple once a certificate is available, and refuses to make a final version without that unless it is asked for. The disk image holds only Filewirl and the Applications shortcut.
- Windows: the installer names its publisher and carries Filewirl's icon and artwork.
- Linux: the DEB asks for `curl`, which updates need; icons in every size and a listing for software centres.

### Fixed in the interface
- In file tools, the result stays on screen after extracting a password-protected archive, or when a table preview finishes loading after the job.
- Dropping a PDF together with other files opened PDF tools without mentioning the rest; the page now offers to open them, and the drop area says it takes every kind of file.
- In Settings, the sidebar, notification and support rows squeezed their descriptions into a narrow column.
- The Mac installer window keeps the first-open instructions visible when Finder shows its path bar.
- Opening the file list no longer stretches the tool's title: the list has its own row, the full width of the window, in every tool. Files without a picture get shorter tiles.
- PDF details show each value beside its own label.
- When an automatic image preview failed, the button to try again did not appear.
- Segmented choices are even and centred in every tool, slider tracks line up, and refused, locked or online-only files say what to do about it.

### Tool upgrades in 0.8.0
- PDF: a page editor for signing, filling, marking and redacting, with search to redact; blank pages; splitting by bookmarks or file size; watermarks repeated over the page; Bates numbers; a crop frame.
- Images: ready-made looks, white balance, vibrance, highlights, shadows, sepia and straightening; watermarks at any angle or repeated.
- Audio and video: split at points you mark or into equal parts; a target size for video; frame stepping.
- Spreadsheets, slides and documents: the whole sheet with search, selection and totals; slide thumbnails and speaker notes; go to a page.
- Data and files: highlighting and the line of an error; changes side by side, also in the wording of Word files and PDFs; duplicate groups; more ways to rename.
- Home opens whole folders, chosen or dropped, with progress and Cancel. Links and hidden files are left out, and results keep the folder's layout in file tools.
- Fixed: a success message could replace an error before it was read.
- Fixed: on a Mac, undo and redo of PDF pages did nothing after a button had been clicked.

### Website and project, after the first beta.1 review
- A reference page for each of the 87 tools under `/tools/`, with formats, steps, limits and questions; unreleased tools are labelled.
- Site icons are full-bleed squares, so search results and phones no longer frame them in white.
- GitHub funding links (GitHub Sponsors and Buy Me a Coffee).

### Fixed in 0.8.0
- Merge PDFs counts the pages of every file in its summary, not just one of them.
- The sidebar shows the pre-release label of the build.
- Choosing or dropping PDFs on Home no longer opens Organise PDFs by itself, and a mixed selection now asks which files to work on, as Wirl's More tools does.
- After a PDF or file tool had been opened, Settings, Home and other pages could be laid out wrongly.
- Success notifications close within six seconds.

### Added
- 15 new tools, for 87 in all: Sign and add to PDF (a visual signature, never a certificate one), Fill PDF form, Redact PDF (marked pages become pictures), Headers and footers, Image watermark on PDF, Resize PDF pages, Compress PDF to a size, Repair PDF, Add audio to video, Remove media metadata, Convert subtitles (with retiming), Extract subtitles, Add subtitles to video, Make barcodes and Read barcodes.
- Image size targets for AVIF, loudness normalisation, video speed, and folder totals and largest files in File information.
- Studio sliders (quality, size, opacity, volume, spacing, padding, strength, sharpen, noise) now sit beside an exact number box with a unit and a reset button; the track does not move while you drag.
- HEIC opens and saves on Windows through Windows' own codec (it needs Microsoft's HEIF Image Extensions and HEVC Video Extensions) and on Linux through the computer's libheif. Nothing is bundled. Verified on Windows 11, Ubuntu, Debian and Fedora (with RPM Fusion's libheif-freeworld); openSUSE opens HEIC with Packman's FFmpeg but has no HEVC encoder to save it.
- Website: `?ga_debug=1` for Google Analytics DebugView (consent still required), a note when your browser's privacy signal turns analytics off, and live checks for Analytics, Lighthouse and axe on https://filewirl.app.
- `pdf protect --allow-edit` (let a reader change, comment on, fill and rearrange the protected PDF) and `--colour` for `pdf number` and `pdf watermark`.
- `docs/tool-settings-verification.md`: every setting of every tool, measured with an independent reader, and `scripts/test-settings-matrix.py` to repeat it.
- Phone video (H.264 or HEVC, usually with AAC sound) opens in Convert video, Split video, Join videos and Save frames on Windows and Linux, through what the computer has. On Windows that is Media Foundation, Windows' own decoders (HEVC needs Microsoft's HEVC Video Extensions). Anywhere, it is an FFmpeg you have installed, found at run time and never shipped or downloaded. Sideways phone video is turned upright.
- On a Mac, phone video (H.264, HEVC, ProRes) opens in every video tool without FFmpeg, through macOS's own decoders: stills, GIF, WebM, splitting, joining, and MP4 with crop, rotate, flip, speed, frame rate and mute. Quality, bitrate and target size for MP4 still need an installed FFmpeg there, because Apple's converter has no such setting.
- Windows saves MP4, MOV and M4V with Windows' own H.264 and AAC encoders, and M4A and AAC sound the same way. With an installed FFmpeg that has an H.264 encoder, Linux saves them too.
- Convert video saves HEVC on Windows and Linux, and ProRes in MOV, wherever the computer has an encoder. Windows' encoder is tried on a few frames before it is offered. CAF sound is saved on every system.
- Settings, under Advanced, lists for H.264, HEVC and AAC which route opens and saves each on this computer.
- Test videos (H.264, HEVC, sideways H.264) and tests that run them through every video tool; CI runs them on Linux against an installed FFmpeg and on Windows against Media Foundation.
- `docs/tool-verification.md`: what was verified for each tool 0.7.0 has, on which system, and the known limits.
- A default output folder for Studio tools, and in Settings: clear temporary files, copy diagnostics (no file names or paths) and reset settings.
- Wirl offers actions for subtitle files, split parts and damaged PDFs, and more on macOS.

### Changed
- Studio has separately designed light and dark palettes, used by every screen.
- Home shows your latest task with ways to continue it, earlier tasks, a drop area and the tools you use, in place of separate cards.
- Settings and About show the Buy Me a Coffee and GitHub Sponsors buttons. The note at the bottom of Home appears at most once every three days and can be turned off for good.
- Every Studio settings screen uses one shared set of controls.
- Merging, splitting and extracting PDF pages keep bookmarks, form fields, tags and internal links; anything still left out is listed.
- When a codec cannot be opened on this computer, the message names the codec and what would add it, instead of a general refusal.
- On a Mac with FFmpeg installed, crop, rotate, frame rate and bitrate settings, and MP4 output from them, now work on H.264 video instead of being refused.
- The redistribution review, notices and docs no longer say AAC is "not taken on". Filewirl's own sound decoder has always read AAC-LC (symphonia, MPL-2.0); the documents now say so, say what the licence does and does not cover, and mark the AAC patent question as undecided.

### Fixed
- A run that failed could show a green Done button, and a Finished notification when you were on another page.
- On Linux, HEIC was offered when libheif was installed without its HEVC decoder.
- Indenting deeply nested JSON could run for minutes; archive conversion had no total size limit; a converter writing many errors could hang a job; sparse files in TAR archives were dropped.
- Wirl on Windows and Linux lost a selection made while an action was running.
- Typing in the preview zoom box while the picture's fit size changed (a layout change, such as switching to Side by side) no longer has your digits added to a stale number: typing 175 could become 59175 and show 800. The box now keeps what you type while it has focus.
- The top bar of Studio is nearly opaque, so a heading scrolled under it no longer shows through the breadcrumb where the blur is not drawn (seen in the packaged Windows view).
- The action bar under a tool's settings (the button that runs the tool) no longer overhangs the rounded settings panel by a few pixels; found in the packaged Windows and Linux screenshots and now checked in both browsers.
- Choosing a zoom while an edit preview was still being made no longer gets undone when the preview finishes; a new preview still opens fitted unless you picked a zoom meanwhile.
- Dropdown lists in Studio were drawn in the wrong place in WebKit and Firefox (the top bar's blur made it their reference point), could run past the bottom of the window, and closed when WebKit reported a resize that changed nothing. Lists now open at the app root on the side with room.
- Dragging a sidebar or panel handle no longer selects the text under it (WebKit), and the check no longer fails on a small display that hides the handle.
- Converting data to CSV or TSV now applies the delimiter and header settings it accepted and ignored; `pdf compress --no-compress` is refused instead of silently ignored; a missing output folder is named instead of reported as a missing file; and batches in seven more tools report each file as it finishes.
- An XML file nested tens of thousands of levels deep could abort the whole job. XML nested more than 400 levels is now refused with a message.
- Converting text with a very long unbroken line (a 2 MB line took five minutes and over a gigabyte) to PDF now takes a fraction of a second.
- A sound file given to a video tool is now said to have no picture, not to be damaged.
- On a Mac, video settings that macOS cannot apply when saving MP4, MOV or M4V now say so, rather than blaming a missing media engine.
- Saving data as TOML with a whole number TOML cannot hold now says so, and a backwards PDF page range such as `3-1` now says what is wrong.

## [0.7.0] - 2026-12-13

### Fixed
- Cancel now stops an AVIF export at once instead of after the whole encode.
- Cancel now stops while a large file is being written into, or checked in, a TAR archive.
- A damaged AVIF picture is now refused with a message. It could end the whole job, losing the files still waiting. AVIF pictures are decoded in a separate process.
- Icons whose pictures are stored without a transparency channel now open instead of being refused.
- A small file opened straight into a tool, such as a CSV or JSON from the file manager, could vanish and leave an empty screen. It now stays.
- A file that cannot be read is described as damaged or unsupported, not as "not supported yet", and the app no longer calls itself a developer preview.

### Added
- Website guides for 16 everyday tasks, each stating what works on which system.
- A privacy page. Optional Google Analytics 4 for the website, off unless configured, asking first and loading nothing from Google until accepted (`GA_MEASUREMENT_ID`). The desktop app has no analytics.
- Website address (`SITE_URL`) and Search Console token (`GOOGLE_SITE_VERIFICATION`) come from build settings, with migration steps for filewirl.app in `docs/domain-migration.md`.
- The download page and install commands update themselves from each published release.

### Changed
- Wirl no longer draws empty positions: on every system the wheel shows only real actions and shares the whole ring between them.
- Studio's breadcrumb tool switcher keeps a usable size and wraps in narrow windows. The install command on the download page no longer has a scrollbar over its text.
- The website lists only tools that exist; the "Planned" entries are gone. It no longer publishes FAQ rich-result markup, which it is not eligible for.
- One checksum-verified install command each for macOS, Windows and Linux. The installer script is verified before it runs instead of being piped into a shell, and it upgrades an existing copy without removing it first.
- Updated `serde` and `pin-project-lite` past releases withdrawn from crates.io.

## [0.6.0] - 2026-12-11

Version 0.6.0 preview. A review of every tool, screen and platform package.

### Added
- Filewirl appears under Open With on macOS, Windows and Linux, without taking over any default app.
- Tiled AVIF pictures, as Apple devices save large photos, now open.
- Windows and Linux: closing the window keeps Filewirl in the tray.
- A component inventory (`assets/licenses/sbom.cdx.json`) and an automated licence check.
- Category pages show the files you opened and list the tools that read them first.

### Changed
- Closing Studio no longer cancels a job that is writing files; quitting still does. Quit Filewirl on macOS also quits Studio.
- Every tool shows the same upload screen.
- JPEG photos go into PDFs as they are, so the PDF stays close to the size of the photos.
- Video size presets follow the shorter side, so upright video keeps its detail.
- AVIF saving is about a quarter faster.
- Update downloads resume after a dropped connection and no longer have a 15-minute limit.
- Error messages name the file and say what happened, without internal codes.
- The Finder Service and file-manager entries are all called "Quick actions with Filewirl".

### Fixed
- macOS: no tool could save to an exFAT or FAT drive.
- HEIC and AVIF photos were identified as videos.
- Opening pictures: JPEGs with extra data or an HDR gain map, 16-bit PNG and TIFF, some PNG, BMP, GIF and SVG files were refused.
- Formatting or converting data could change it: XML order and comments, TOML dates, long JSON numbers, multi-document YAML, duplicate CSV headers.
- Spreadsheets: very small numbers, long durations, large ID numbers and impossible dates came out wrong or stopped the job.
- Documents: footnotes, equations, some table rows and shape text were dropped; web pages and RTF lost links, tables, spacing or non-Latin text.
- PDF: page numbers and watermarks could remove page content; some extracted pictures came out wrong; merging now warns about bookmarks and forms.
- Audio and video: titles and cover art were lost; peak levelling, 24-bit joins and surround downmixing were wrong.
- Archives: dates, executable files and empty folders were lost; creating an archive from a folder flattened it.
- The table editor could drop columns it had not shown.
- Large previews and long jobs could fail with a reply-size error.
- Images: removed pictures came back after adding more, "+ Add images" replaced the selection, and saved results stopped opening after choosing other files.
- Search opened the wrong tool for several requests.
- Unpacked files lost the system's downloaded-file mark; names Windows cannot store are now made safe.
- Windows and Linux installers were missing three third-party notice files.
- macOS: the menu bar app kept running the old version after an in-app update.

## [0.4.1] - 2026-12-10

Version 0.4.1 preview.

### Added
- Pictures in Word, PowerPoint, OpenDocument, e-book and self-contained HTML files are kept when converting to PDF, DOCX, ODT, RTF or HTML.

### Changed
- PDF documents are read with the same text reader as Extract PDF text.
- Wide tables in PDF output are split into parts that repeat the first column.
- Video conversion offers only the formats it can make from the chosen files; opened slides go to Presentations.

### Fixed
- Word lists defined by styles, text boxes and inline form fields were lost; OpenDocument list kinds were guessed from names; merged cells shifted columns.
- PDF to Word or text put each word on its own line; right-to-left text came out reversed; rotated pages reported no text.
- Files opened from Finder were ignored while a tool or category screen was showing.
- 5.1 audio could not be saved as AAC or M4A; YAML merge keys were not applied.
- The "not a format this tool reads" notice is aligned with the page.
- macOS video previews were black until played; lengths under a minute showed seconds only.

## [0.4.0] - 2026-12-10

Version 0.4.0 preview.

### Added
- Visual previews: PDF pages, Word pages, PowerPoint slides, and other documents as the pages they become.
- `scripts/test-tool-matrix.py` runs every file tool against every format it reads.

### Changed
- Each tool offers only the formats it reads and sets other selected files aside.
- New installs check for a new version once a day; the welcome screen or Settings turns this off.
- The creator's name in About is highlighted and opens the website's creator section.

### Fixed
- Extract PDF text, Crop PDF, Convert and Combine documents and Extract media could not choose PDF files.
- macOS: converting MP4, MOV or M4V from Studio always failed.
- QuickTime (MOV) movies, including iPhone video, were read as having no picture.
- Editing tags in an `.ogg` file holding Opus audio was rejected as invalid.
- macOS setup: folder access that stayed refused after an update can be asked again; start at login recovers from an older registration.
- Clearer messages when a file has no pictures to extract or uses a video codec the engine can't read.
- 7Z, BZ2 and XZ files can be dropped on the window.

## [0.3.1] - 2026-12-09

Version 0.3.1 preview.

- The macOS About box shows the real version; one `VERSION` file drives every manifest.
- Styled macOS disk image; simplified install guide ([installation](docs/installation.md)); install script no longer touches quarantine attributes.
- Menu-bar icon is a solid mark; "WebP compression" setting row wraps in narrow panels.
- Release workflow takes its notes from `docs/release-notes-<version>.md`; superseded development notes removed.

## [0.3.0] - 2026-12-09

Version 0.3.0 preview.

### Added
- PDF watermarks and page numbers are previewed on the page before saving.
- Studio notifications on macOS (not yet seen on a real desktop).
- Update downloads can be cancelled and retried, and the update notice postponed.
- Wirl for Windows and Linux (not yet run on either): a six-position radial window opened from file-manager menus, hand-off to Studio tools, and optional notifications.
- Repository hygiene: security policy, code of conduct, issue and pull request templates, this changelog,.
- [Development guide](docs/development.md), moved out of the contributing page.
- In-app updates for the Windows installer and the Linux AppImage, with download progress; deb and rpm installs are only told about new versions. See [updates](docs/updates.md).
- Named quality choices (with an exact Custom value) for JPEG, WebP, AVIF and HEIC, Low, Standard and High resolution for PDF to images, and common resize sizes.
- Studio previews the start of text, data and checksum files, before and after processing.
- Archives: browse contents with sizes, extract only what you tick, and check an archive for damage.
- Video: split into equal parts, join videos, and change the aspect ratio by cropping or adding bars.
- Audio: split into parts, change speed without changing pitch, shorten silences, and edit tags in copies.
- GIFs: resize, change speed, limit frame rate and reduce colours.

### Changed
- Every choice in Studio uses Filewirl's own dropdown, and confirmations use Filewirl dialogs.
- README rewritten as a short product page.
- Technical settings sit under one Advanced section per tool; image and PDF tools gain Reset, and settings no longer carry from one file or PDF tool to another.

### Fixed
- File tool settings that were ignored, silently clamped or offered where they could not work, including trim and fades when combining audio, low-rate M4A saving and QR picture size.
- A watermark marked Diagonal away from the centre was silently drawn straight.
- Unexpected failures show a plain message instead of a script error.
- Converting to XLSX no longer fails for long file names containing emoji.
- Linux: short videos stay near the chosen bitrate.
- Windows: Cancel stops the media engine and cleans up, no console windows open, and "show in folder" passes Explorer an ordinary path.

## [0.1.0-preview.2] - 2026-12-03

macOS developer preview (Apple silicon and Intel, not notarized). See the [release](https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.2).

## [0.1.0-preview.1] - 2026-12-03

First macOS developer preview. See the [release](https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.1).

[Unreleased]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.8.0...HEAD
[0.1.0-preview.2]: https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.2
[0.1.0-preview.1]: https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.1
