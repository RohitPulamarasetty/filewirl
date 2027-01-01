# Changelog

Notable changes to Filewirl. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

The published release is 1.3.0.

### Changed
- The app and website icons show the Filewirl logo on a pale lavender background instead of a near-black one.

## [1.3.0] - 2026-12-31

### Added
- Print pictures (CMYK JPEG and TIFF), grey and table colour profiles, 16-bit and palette TIFFs, and HDR pictures open in every image tool. Colours are converted to what a screen shows.
- When a file holds several pages or moves and a tool uses only the first, the result says so. PDF notes also reach Wirl.
- ZIP archives packed with Deflate64, which Windows uses for files over 2 GB, LZMA or PPMd can be opened.

### Changed
- How large a picture can be follows the computer's memory: 268 million pixels with 4 GB, 536 million with 8 GB, and more above that, with up to 65,535 pixels on a side. It was 150 million and 30,000 on every computer, which refused some photos of 3 MB and less.
- PDFs can be up to 1 GB with 4 GB of memory, 2 GB with 8 GB and 4 GB with 16 GB.
- Archives of any size can be packed. Unpacking stops past 64 GB only when the archive grows to over 1,000 times its own size.
- Compressing a picture to a chosen size needs at most eight attempts for each picture size instead of about fifty.
- A large picture saved as ICO from the command line becomes an icon of 16, 32, 48 and 256 pixels. It was refused.
- GIFs can have up to 65,535 frames. It was 200.
- PDF pages can be saved as pictures of up to 200 million pixels, enough for an A0 poster at 300 ppi, and all pages of a PDF at once.
- A picture watermark can be in any script the computer has a font for, such as Telugu, Arabic or Chinese.
- A picture of any size and format the image tools read can be placed in a PDF. A very long one is made to fit.
- A selection can hold 10,000 files instead of 1,000, and Verify a file takes as many instead of 100.
- A file is read by its contents, so a picture with the wrong extension opens.
- SVGs with embedded pictures, a doctype, links or repeated names are drawn. Scripts never run and nothing outside the file is loaded.

### Fixed
- Pictures with a colour profile were refused by several tools and formats.
- Pictures with a ProPhoto profile, or another given as a plain gamma, came out dull and dark.
- Images to PDF, PDF pages to pictures, Split an image, GIF frames and documents refused pictures over about 178 million pixels.
- BigTIFF files were refused, and transparency in CMYK and Lab TIFFs was lost. TIFFs saved with transparency now say so, which some programs need.
- JPGs longer than 65,500 pixels were written although almost no program opens them. The message names the limit and what to use instead.
- Converting a document to PDF left out the colour profile of its pictures, so photos from recent phones looked dull.
- Text in Telugu, Bengali and other joining scripts could fall apart in PDFs, PDF watermarks and SVGs, and Arabic beside Latin text in a watermark was drawn backwards. Copying such text from a PDF Filewirl made gave wrong letters.
- Converting an Office document, presentation or workbook says which parts are left out, such as headers, comments and charts. RTF text boxes are kept, and text deleted with changes tracked no longer comes back.
- A GIF with a frame partly outside its canvas, or without its last byte, was refused.
- Damaged photo details no longer stop a picture from being converted. They are left out, and the result says so.
- A CSV that starts with Excel's `sep=;` line is read with that separator, and the line is no longer a row of the table.
- A YAML file with labels such as `!Ref`, common in cloud templates, was refused.
- Unpacking a `.gz` or `.tar.gz` made of several joined parts, such as rotated logs, kept only the first part and reported success. All parts are unpacked.
- Videos keep their colours. On a Mac without FFmpeg and on Windows, many MP4 and MOV files came out with greens and purples visibly off, or too bright. So did JPG frames, and GIFs of some HD videos, on every system. Motion JPEG videos from older cameras keep theirs on a Mac too, and so does ProRes.
- A job that waits for another one is no longer overtaken by jobs started later.
- Windows: Escape and Enter reach Wirl's result after a drop, even when File Explorer kept the keyboard at first.
- macOS: a good video was sometimes called damaged when Apple's decoder let go of it. Filewirl tries again. If macOS's video system stops answering, the job ends with a message instead of waiting for ever.
- macOS: AVI films in plain MPEG-4 were called damaged. They open now. The kinds macOS can't read, such as many Xvid films, are named as that.
- XML with a `<!DOCTYPE` line, such as an Apple property list, was refused.
- A ZIP packed with a method Filewirl can't read was called damaged. The message names the method.
- Colour changes take between a third and two thirds of the time on large pictures.
- A job waiting behind another gave up after five minutes. It now waits until the other ends or you cancel it.
- macOS: when a job finished almost at once, the card with the result stayed at the height of the progress card and its title and close button were cut off. It now grows to fit.
- macOS: that card comes back into view when the display it was on is unplugged.

## [1.2.0] - 2026-12-30

### Changed
- Every section page shows the chosen files at the top, as Images did: how many there are, a list to look through or take one off, **Clear** and **Add**.
- Files dropped on a section page go to the tools that open them. Those that belong to the page are added; anything else, a folder or a mixed group is sorted as on Home. Dropping more images adds to the ones already open.
- Verify a file has the same files bar as the other tools, so files can be added or removed one by one.
- Wirl looks the same on macOS, Windows and Linux. The wheel on Windows and Linux takes the Mac's look and no longer draws a number under each action; the keys 1 to 6 still choose one.
- The centre of the Mac's wheel is rebuilt. It keeps the name of what you chose, explains the action under the pointer below it, and measures its lines, so long names and explanations stay inside the circle.
- History starts with its totals. Files made in the current session appear once, under Today; if History is off, they are listed on their own.

### Fixed
- Every tool keeps its settings while you look at another page or tool. Opening Settings, History, Home or another tool and coming back reset them in 78 of the 89 tools. Passwords are still forgotten when you leave for another tool.
- Verify a file and Extract GIF frames ignored files dropped on them.
- One damaged picture no longer refuses the whole group. The others open and the damaged one is named.
- Files added on the Archives page stay there, ready to pack.
- What's new, under Updates, shows headings and lists instead of raw text.
- macOS: a damaged HEIC photo that made the system decoder wait for good held up the whole batch. It is now given up after a time limit, and the other photos continue.
- About: scrolling to the end no longer moves the page behind it.
- History keeps its search and filters while you look at another page.
- A problem reported by an image tool no longer shows on the History page.

### Security
- Linux: `zbus` and `zvariant` are updated. Another program on the same computer could cut Filewirl off from D-Bus or make it use a lot of memory (RUSTSEC-2026-0740 and 0741).

## [1.1.1] - 2026-12-30

No longer offered. Version 1.2.0 has all of its changes.

### Fixed
- Studio's Home page kept the processor busy while nothing was happening on computers without a graphics card. Its background no longer moves.
- On Windows 11, a silent uninstall while Filewirl was open for the first time could stop halfway and leave the app installed.
- On Linux desktops that use Wayland, Wirl opened from the file menu could stay invisible.
- On the Mac, **Compress…** in Wirl could refuse an ordinary phone photo with the limit it offered first. It now offers 1 MB and may make the picture smaller to reach it.

## [1.1.0] - 2026-12-29

### Added
- A page viewer for every PDF tool. It shows every page of a document of any length, with zoom, thumbnails, go to page and keys, and draws only the pages you look at.
- Compare a picture with its original at actual pixels, with a divider you can drag or move with the arrow keys.
- Previews for more kinds of file, and a button to try again when one can't be drawn.
- A **Guide** button in each tool. It opens that tool's page on the website in your browser.
- The Linux packages read text in scans without installing anything, for English. An installed Tesseract still comes first and adds its languages.
- Wirl on Windows and Linux: hold Shift while you drag files and drop them on an action. Settings, Wirl and startup turns it on, off, or on for every drag. Native Wayland windows don't let other programs see a drag, so there Wirl opens from the file manager's menu, and Settings says so.

### Changed
- Search understands misspelt words and words run together. It still works without a connection.
- Compress PDF packs text, fonts and drawings tighter without touching the pictures, and never saves a copy that isn't smaller: it says the file is already compact.
- Compress PDF leaves charts, screenshots and line art lossless, because JPEG would blur them.
- Trimming video and sound happens in one place: drag the two ends of the timeline, or move them with the arrow keys one picture at a time. The second trim slider and the separate seek bar beneath it are gone.
- The start and end boxes, the timeline and the player always show the same times.
- File sizes are counted one way everywhere: 1 MB is 1,000,000 bytes, as in Finder. The same file could read 9.4 MB in its result and 9.8 MB in History. *Split a file*, *Split PDF* and `pdf split --max-size` use the same megabyte.
- Sliders look the same everywhere and show how far they are set. Those that go both ways colour from zero.
- The buttons for zoom and comparing sit above the picture. They used to cover part of it.
- Each choice is made in one place. Videos have one Play button, Extract GIF frames one frame picker, and Edit a table picks its sheet above the table. Resize, Crop and Canvas no longer have a switch for the only thing they do, and Create icons only makes icons.
- Extract GIF frames shows the chosen frame at once, without a button to preview it.
- Every setting's name has the same look, and choosing a picture uses one button instead of the browser's own.
- A finished run is headed Result in every tool, and a page with one kind of tool no longer has a filter.
- Tool cards have the same height and larger text on every page.
- The wheel on Linux is drawn at once. The first one could take most of a second.
- Wirl on the Mac opens sooner for large tables, archives and many files: it looks at what each file is without reading all of it, several at a time.
- HEIC is offered for saving on Windows and Linux when the computer has the codec, and search says what is missing when it doesn't.
- On Linux, another program could stop Filewirl's notifications until a restart, through a flaw in the `zbus` library (RUSTSEC-2026-0724). The library is updated to a fixed version. See the [security notes](docs/security.md).

### Fixed
- *Crop PDF* and other tools with small number boxes: a changed number stays readable. Its reset arrow took the room, so 10 looked like 1. *Split CSV* shows its largest row count in full.
- *Split image* and *Combine images*: the name boxes under Advanced use the full width. In a narrow window every page keeps one left edge.
- After *Reset settings*, image tools save beside the originals again instead of in the last folder chosen.
- On Windows, an MP4 could come out at up to ten times the bitrate you chose, without a word, and Smaller could be nearly as large as High. An installed FFmpeg with x264 now does those jobs and keeps to it. Without one, Windows' own encoder still can't go very low, and the result says what rate it reached.
- On newer versions of Windows, M4A at 64 kbps failed with "The completed output failed validation". On older ones, AAC and M4A could be saved at another bitrate than the one chosen, without a word. Both were always saved in stereo at 48 kHz, whatever *Channels* and *Sample rate* said. Mono and 44.1 kHz are kept now, and only rates that encoder has are offered. Only the bitrates Windows has are offered now.
- *Add audio to video* and *Add subtitles to video* offered formats that could never hold the film as it is, such as WebM for a phone's video, and then refused. Only those that can are offered now.
- On a Mac, a video job failed with "Cannot Decode" when other apps held every video decoder. It waits up to ten seconds for one now, and then says what is wrong. If macOS lets go of a sound film part way, the job starts it once more before it calls the film damaged.
- A video saved as MP4 or MOV at another speed on Windows, or through an installed FFmpeg, ended up to two pictures late. With the FFmpeg of Ubuntu 22.04 it was refused as damaged.
- HE-AAC sound, common in radio recordings and small downloads, lost everything above about 11 kHz, and sometimes became mono, without a word. It is read whole now by macOS, Windows or an installed FFmpeg. Where nothing can, the file is refused and the reason given.
- A tool opened right after Filewirl starts stays open, with the files chosen in it. The app could go back to Home and forget them once it had finished starting.
- *Blur and redact*, *Redact PDF* and *Sign and add to PDF*: an area or mark added with the button goes beside the last one. It lay exactly on top, so a second press seemed to do nothing.
- Sound saved as M4A or AAC no longer offers 96 kHz, which AAC here can't hold. It was saved at 48 kHz, with a notice.
- *Split PDF* by size works at 0.05 MB, the smallest size it offers. It was refused.
- *Images to PDF* says that spacing needs more than one image on a page, and *Combine images* offers alignment only where the images can differ in size. Both settings could be changed without any effect.
- A preview of edits that is interrupted, for example while the app is still starting, is made again. It could stay missing until a setting was changed.
- Pressing ⌘+ or ⌘− (Ctrl on Windows and Linux) quickly changes the interface size by every press. A late answer could undo a step.
- A short message such as "Diagnostics copied" closes by itself again after an earlier one was dismissed with the pointer resting on it. On macOS and Linux it could stay until it was closed by hand.
- *Edit a table*: Reset no longer leaves a workbook with several sheets unable to save. It asked to choose the sheet to edit, and choosing the one on screen did nothing.
- A PDF opens and shows its pages at once while another Filewirl window, the menu-bar app or the command line is converting something. It used to wait in line behind that job, for up to five minutes. The same goes for reading audio tags and archive contents.
- Dragging a page to the edge of a long PDF scrolls at the same speed on every computer and screen.
- *Audio tags*: a comment can be saved in MP3, FLAC, Ogg and Opus files, and a composer in M4A files. Filewirl wrote these tags but did not recognise them when it checked the copy, so it refused to save. An MP3 comment now goes where other players look for it.
- On Linux, videos and recordings play in the window. Studio showed still frames, and said it couldn't play any sound, because WebKitGTK plays nothing from an app's own address. Files over 256 MB still show still frames.
- Reset works the same way in every tool: all settings go back to how the tool opens, the files stay, and the button says it is done.
  - It is there after a run too, and brings the settings back. PDF, audio, video, document and file tools took it away once a result was shown.
  - It stays in view while the settings scroll. In the PDF tools, *Combine images* and *Split image* it scrolled away.
  - It resets where files are saved. The image and PDF tools stayed on "Selected folder", and could not run if no folder was chosen.
  - *Blur and redact* lets go of the drawn areas, and a page range typed in a PDF tool no longer comes back.
  - The audio tools go back to MP3 where AAC can't be written. They chose WAV.
  - *Verify a file* has one.
- The output format in use is always among the one-click formats of the image tools.
- Reset settings, on the Settings page, also resets the grid or list view of All tools.
- *Images to PDF*, *Combine images* and *Split image* say what is missing when their button is off, such as a folder to save in.
- Reset also replaces a colour code that is still being typed.
- In a narrow window, or with the settings hidden, a finished result now comes into view. It was left inside the closed settings panel, so only “Done” was visible. The image tools also scroll to the saved copy under the picture.
- The settings panel of the PDF, GIF, *Combine images* and *Split image* tools has a close button in a narrow window.
- *Extract GIF frames*: the picture no longer covers the frame slider in a small window, and saved frames are listed at the top of the panel.
- *Verify a file*: finished files keep the full width of the list.
- A preview that is still loading when its result is closed no longer raises an error in the background.
- Screen readers can tell the page buttons of the original from those of the result.
- Voice control can press the theme switch, *Use again* and the files bar by the words they show. Their spoken names left those words out.
- Settings could not be opened again after its panel was closed.
- **More tools** in Wirl opened the tool used last instead of the tools that fit the chosen files.
- For a video without sound, such as most screen recordings, Wirl's first suggestion was *Audio only*, which could only fail. It is no longer offered.
- For an animated GIF, Wirl offers *Edit GIF* and *Get frames*. On Windows and Linux it only offered a ZIP, and on the Mac a selection with a moving picture in it opened no wheel at all.
- On the Mac, Wirl offered to turn a CSV file into a CSV. It now offers Excel, JSON and, for several files, Combine.
- A tip reading "Reading files…" could cover the middle of the Wirl wheel on Windows and Linux.
- The crop box could not be made small, jumped when it was grabbed near an edge, and lost its settings panel.
- Contact sheets drew file names in Arabic, Hebrew, Hindi, Thai, Chinese and Japanese as rows of one symbol, and put accents beside their letters.
- Creating an archive left out very deep folders and some hidden files without saying so. They are now included or named.
- A TAR file could make Filewirl read far more than its limit through entries it skips.
- Joining parts without their manifest could save a shortened file. A rename that failed half way could leave some files with their new names.
- New files on macOS and Linux keep the permissions of a private original.
- The copy of a password-protected PDF opens without a password, and the result now says so.
- **Clear temporary files** could remove the files of a job that was still running.
- History: a change that could not be saved looked saved, expired entries could stay on the disk, and repeating a task could drop its image watermark or change its output folder.
- Hiding Wirl while it worked lost the files dropped in the meantime, and warnings about files left out were not shown.
- The spreadsheet editor kept your new column names and hidden columns only until the first save. A second save lost them.
- Cancel now stops a large picture at once while it is read, saved or checked, instead of after that step. HEIC still finishes the step it is on.
- Cancel now stops a job within about 15 seconds even when the program reading the file no longer answers.
- The strip of pages beside a PDF scrolled sideways, in all the tools that edit pages.
- Two buttons did nothing: clearing the file in Extract GIF frames, and choosing a subtitle file to look at in Add subtitles to video.
- The end of a trim could not be moved back to the very end of a recording whose length is not a whole tenth of a second, so the last moment was cut off.
- Taking hold of a trim handle off its middle moved it.
- In "Edit a table", choosing another sheet and saving before it had been read could apply the first sheet's removed and renamed columns to it. The columns now wait for the chosen sheet.
- One damaged file stopped the rest of a batch of documents, sheets, archives, sound, video or text, and the page said nothing was saved although the files before it had been. The others are now finished, and each file that failed is named with the reason. Files finished before you press Cancel are listed too.
- Pressing Cancel was reported as an error in most tools. Every tool now says "Stopped. Nothing was saved."
- After a run, a notice could cover the buttons for the new files, and Protect PDF asked for a password again.
- In "Edit a table", choosing another sheet threw away the cells you had changed without a word. It now asks first.
- In "Video to pictures", the end of the timeline chose a moment after the last picture.
- The row with the kept time could sit below the bottom of the window.
- A saved picture could be called 77% smaller beside a comparison saying 78%. Every place now rounds the same way, and dragging across a comparison no longer selects it.
- On the Mac and Linux, the list for switching tools jumped back to the top as it opened, away from the tool in use. Home and End now move through a list whose search box is empty.
- Converting a recording whose frame rate changes, as many phones and screen recorders make, dropped frames when it came from WebM, MKV or AVI. Saved as WebM, or as MP4, MOV or M4V on the Mac, every frame is now kept at its own time.
- When a video has several sound tracks and only the first is kept, Filewirl says so for MP4 on the Mac, split and joined videos, and saved soundtracks too.
- The tools could move under the pointer while a window grew, most of all on Linux when it had just opened.
- When the computer runs out of memory during a job, Filewirl says so. It used to say the file may be damaged.
- Quitting Studio removes the copies it made for previews.
- The Mac menu uses the same words for Wirl as Settings, and Cancel is offered only while something runs.
- Preferences that could not be saved were shown as saved. Many smaller keyboard, focus and label problems were fixed. Screen readers now hear which file an Open button opens and which page a crop edge is on.

## [1.0.0] - 2026-12-25

### Changed
- Colour in the background is softer and different from page to page, in the light and the dark theme. The areas where you work stay plain.
- Home shows one row of tools to try, so the page is shorter.
- A page range outside the document names the pages the PDF has.
- The notice about finished work has a **Show result** button that leads back to it.

### Fixed
- The theme button was empty when the sidebar showed only icons.
- In the welcome window the title floated beside the logo, and on Linux the lines were spread apart.
- A saved recording that the window can't play left an empty box on Linux, the page and zoom buttons wrapped in narrow panels, and page fields showed the browser's own arrows.
- Going to Settings, History or All tools and back reset the tool: its settings returned to the defaults and the list of results was gone.
- "Preparing the text reader" could appear during a later run of Read text in scans.
- Folders unpacked from a download keep the system's download mark on the folder itself, and so do converted archives and joined files. A folder that macOS could treat as an app is shown in Finder and not opened.
- **Clear temporary files** also removes what an interrupted video or sound task left behind.
- On a short window, the sidebar kept the open page out of view.
- The player for a saved video or sound was cut off in the settings panel.
- The preview in Combine images could shrink to nothing in a very small window.
- The website said Convert archives could add a password. The new archive is never protected.

## [0.9.0] - 2026-12-24

Replaced on the day it came out by a build with the new Home, Settings and About. The version number is the same, so the app can't offer it as an update: if you installed 0.9.0 before this change, download it again.

### Added
- **Read text in scans** turns scanned PDFs, photos and screenshots into a searchable PDF, text, Markdown, Word or JSON. It uses the system's recogniser: Vision on macOS, Windows' own, or an installed Tesseract on Linux. Pages that already have text are kept as they are.
- **Pages per sheet** puts 2, 4, 6, 8, 9 or 16 PDF pages on each A4, A3 or Letter sheet, or lays them out as a booklet.
- Photos with their own colour profile can be saved as AVIF, HEIC, GIF, BMP, JXL and ICO. The colours are converted to sRGB, and the app says so.
- The picture you chose is shown in Read text in scans and in the QR and barcode readers, and pictures have thumbnails in the file list of every file tool.

### Changed
- Home has a new layout. Search and the drop area stand side by side, followed by your most used tools, your last tasks and a few tools to try that change every week.
- **Most used** on Home follows how often you open each tool, and tools you stop using move down. The counts stay on this computer, and Settings can clear them.
- Settings and About have a new layout that uses the whole window. On wide screens settings stand side by side.
- The update box in About is centred.
- Undo, redo, turn and reset buttons use the app's own icons, so they look the same on every system.
- Studio remembers its window size and position.
- Settings and History can be opened while files are being processed. The notice shows progress and leads back to the tool.
- When a setting can't work, such as margins larger than the page, the reason is shown next to the main button before you run it.
- Combine images and Split image have a Reset button like the other tools, and it also resets the arrangement.
- The file list has one scrollbar, and its last file is always reachable, even in the smallest window.
- Tool cards show their whole description. The light theme on Home is softer.

### Fixed
- Page thumbnails in the PDF tools covered each other and their labels at the Large size, and at Medium on big screens.
- Stopping Read text in scans now works at once, also while macOS or Windows is still loading its text recogniser.
- The Search button in the sidebar was squashed in a short window with enlarged text.
- Joining videos into MP4 on a Mac without FFmpeg was refused in Studio.
- WebP quality was ignored in Combine images and Split image.
- A video crop larger than the picture was reported as a damaged file.
- A preview that was still loading could stop a save, or show up as its error.
- Choosing a custom video bitrate started with an empty field that kept Save disabled.
- Lists opened with the mouse on a Mac didn't respond to the keyboard.
- On Windows, files opened in a tool from the file manager or Wirl could go missing, leaving the tool empty.
- A closed "Working on" notice came back with the next progress message.
- A tool used earlier could show "Finished" for work done in another tool.
- Notifications ran out while the window was in the background.
- Reset left some settings of a tool unchanged.
- The buttons on PDF page tiles were hidden on touch screens.
- Copying a checksum gave no feedback.
- `filewirl tool --list` showed three tools twice, and failed when its output was cut short, as with `head`.
- Home and History said "smaller" about text taken out of a scan.
- With Stage Manager on a Mac, Wirl's messages and its Resize, Compress and Crop windows disappeared when another app came forward.

## [0.8.0] - 2026-12-23

The first full release. See the [release notes](docs/release-notes-0.8.0.md).

### Added
- 15 tools: Sign and add to PDF, Fill PDF form, Redact PDF, Headers and footers, Image watermark on PDF, Resize PDF pages, Compress PDF to a size, Repair PDF, Add audio to video, Remove media metadata, Convert subtitles, Extract subtitles, Add subtitles to video, Make barcodes and Read barcodes.
- HEIC on Windows through the system codec, and on Linux through libheif.
- Phone video (H.264 and HEVC) in every video tool: through macOS and Windows themselves, and through an installed FFmpeg on Linux.
- Windows saves MP4, MOV, M4V, M4A and AAC with its own encoders. Convert video saves HEVC and ProRes where the computer has an encoder. CAF is saved on every system.
- PDF: a page editor for signing, filling and redacting with search, splitting by bookmarks or file size, blank pages, repeated watermarks and Bates numbers.
- Images: ready-made looks, white balance, vibrance, highlights, shadows, sepia, straightening, watermarks at any angle, and target sizes for AVIF.
- Audio and video: split at points you mark, loudness normalisation, video speed, target size and frame stepping.
- Spreadsheets, slides and documents: the whole sheet with search and totals, slide thumbnails and speaker notes, and go to page.
- Data and files: syntax highlighting with the line of an error, changes side by side, folder totals, more ways to rename.
- Whole folders can be opened from Home, and file tools keep their layout in the results.
- A default output folder. Settings can clear temporary files, copy diagnostics and reset everything, and list which codecs this computer has.
- Wirl has actions for subtitle files, split parts and damaged PDFs.
- Command line: `pdf protect --allow-edit`, and `--colour` for page numbers and watermarks.
- An optional support note on Home that can be turned off.

### Changed
- Studio has a new design in light and dark, one layout for every tool, and one set of controls.
- Merging, splitting and extracting PDF pages keep bookmarks, form fields, tags and internal links. What can't be kept is listed.
- When a codec is missing, the message names it and says what would add it.
- The Linux DEB depends on `curl`, which updates need.

### Fixed
- A failed run could show a green Done button.
- A success message could replace an error before it was read.
- Indenting deeply nested JSON could run for minutes, and very deep XML could abort the job.
- Text with a very long unbroken line took minutes to convert to PDF.
- Converting archives had no total size limit. Sparse files in TAR archives were dropped.
- CSV and TSV output ignored the chosen delimiter and header settings.
- Dropping a PDF together with other files opened PDF tools without mentioning the rest.
- Undo and redo of PDF pages did nothing on a Mac after a button was clicked.
- Dropdown lists opened in the wrong place in WebKit and Firefox.
- Typing in the preview zoom box could add digits to an old number.
- On Linux, HEIC was offered when libheif had no HEVC decoder.
- Wirl on Windows and Linux lost a selection made while an action was running.
- A sound file given to a video tool was called damaged.
- Merging or cleaning an empty CSV wrote an empty result.

## [0.7.0] - 2026-12-13

### Fixed
- Cancel now stops an AVIF export at once instead of after the whole encode.
- Cancel now stops while a large file is being written into, or checked in, a TAR archive.
- A damaged AVIF picture is now refused with a message. It could end the whole job, losing the files still waiting. AVIF pictures are decoded in a separate process.
- Icons whose pictures are stored without a transparency channel now open instead of being refused.
- A small file opened straight into a tool, such as a CSV or JSON from the file manager, could vanish and leave an empty screen. It now stays.
- A file that cannot be read is described as damaged or unsupported, not as "not supported yet", and the app no longer calls itself a developer preview.

### Added
- Website guides for 16 everyday tasks, and a privacy page. The website asks before it loads any analytics; the desktop app has none.

### Changed
- Wirl no longer draws empty positions: on every system the wheel shows only real actions and shares the whole ring between them.
- Studio's breadcrumb tool switcher keeps a usable size and wraps in narrow windows. The install command on the download page no longer has a scrollbar over its text.
- One checksum-verified install command each for macOS, Windows and Linux. The installer script is verified before it runs instead of being piped into a shell, and it upgrades an existing copy without removing it first.
- Updated `serde` and `pin-project-lite` past releases withdrawn from crates.io.

## [0.6.0] - 2026-12-11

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

### Added
- Visual previews: PDF pages, Word pages, PowerPoint slides, and other documents as the pages they become.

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

### Changed
- The macOS About box shows the real version; one `VERSION` file drives every manifest.
- Styled macOS disk image; simplified install guide ([installation](docs/installation.md)); install script no longer touches quarantine attributes.
- Menu-bar icon is a solid mark; "WebP compression" setting row wraps in narrow panels.

## [0.3.0] - 2026-12-09

### Added
- PDF watermarks and page numbers are previewed on the page before saving.
- Studio notifications on macOS.
- Update downloads can be cancelled and retried, and the update notice postponed.
- Wirl for Windows and Linux: a six-position radial window opened from file-manager menus, hand-off to Studio tools, and optional notifications.
- In-app updates for the Windows installer and the Linux AppImage, with download progress; deb and rpm installs are only told about new versions. See [updates](docs/updates.md).
- Named quality choices (with an exact Custom value) for JPEG, WebP, AVIF and HEIC, Low, Standard and High resolution for PDF to images, and common resize sizes.
- Studio previews the start of text, data and checksum files, before and after processing.
- Archives: browse contents with sizes, extract only what you tick, and check an archive for damage.
- Video: split into equal parts, join videos, and change the aspect ratio by cropping or adding bars.
- Audio: split into parts, change speed without changing pitch, shorten silences, and edit tags in copies.
- GIFs: resize, change speed, limit frame rate and reduce colours.

### Changed
- Every choice in Studio uses Filewirl's own dropdown, and confirmations use Filewirl dialogs.
- Technical settings sit under one Advanced section per tool; image and PDF tools gain Reset, and settings no longer carry from one file or PDF tool to another.

### Fixed
- File tool settings that were ignored, silently clamped or offered where they could not work, including trim and fades when combining audio, low-rate M4A saving and QR picture size.
- A watermark marked Diagonal away from the centre was silently drawn straight.
- Unexpected failures show a plain message instead of a script error.
- Converting to XLSX no longer fails for long file names containing emoji.
- Linux: short videos stay near the chosen bitrate.
- Windows: Cancel stops the media engine and cleans up, no console windows open, and "show in folder" passes Explorer an ordinary path.

## [0.1.0-preview.2] - 2026-12-03

macOS preview for Apple silicon and Intel.

## [0.1.0-preview.1] - 2026-12-03

First macOS preview.

[Unreleased]: https://github.com/RohitPulamarasetty/filewirl/compare/v1.3.0...HEAD
[1.3.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/RohitPulamarasetty/filewirl/compare/e984d1dbb3b8734e2ee7897827581a5c795b3d2c...v1.2.0
[1.1.1]: https://github.com/RohitPulamarasetty/filewirl/compare/v1.1.0...e984d1dbb3b8734e2ee7897827581a5c795b3d2c
[1.1.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.9.0...v1.0.0
[0.9.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.4.1...v0.6.0
[0.4.1]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.1.0-preview.2...v0.3.0
[0.1.0-preview.2]: https://github.com/RohitPulamarasetty/filewirl/compare/v0.1.0-preview.1...v0.1.0-preview.2
[0.1.0-preview.1]: https://github.com/RohitPulamarasetty/filewirl/releases/tag/v0.1.0-preview.1
