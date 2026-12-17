# Visual and usability audit of every tool screen

Studio built from this branch, driven in a browser with the native side doubled
(`scripts/tool-doubles.mjs`): three files (or two PDFs) with long names, drawn
previews, progress, a disk-full failure and a saved result. Sizes are the two in
`tauri.conf.json`: 1160 × 780 (default) and 360 × 480 (minimum), light and dark.
`scripts/check-tool-screens.mjs` repeats it and writes screenshots when
`FILEWIRL_SHOTS` names a folder.

## Across all tools

- Breadcrumb wrapped onto two lines and the see-through top bar let headings show
  behind it at the smallest window (fixed).
- At the smallest window a long file name ran past the edge of the list and a
  long category name overlapped the breadcrumb arrow (fixed).
- Some labels touched their dropdown ("Image size", "Palette size") (fixed).
- WebKit (the engine of the macOS app) drew no focus ring on natively drawn
  inputs and buttons, such as the page-number box on PDF tools and the preview
  page arrows (fixed).
- The tool list could not be scrolled from the keyboard while work ran (fixed).
- Success is reached with Enter on the run button; search and option lists close
  with Escape and give focus back; every Tab stop is visibly marked. Slider focus
  is drawn on the thumb, which the script cannot read.
- Drop handling: hover, leave, failure and accepted files were sent over the same
  channel messages the native side uses. Animation, Verify a file and the typed-text
  start cards of Make QR codes and Make barcodes are not covered by the drop
  check (the typed cards do show that dropped files are accepted).

## Per tool

| Tool | Findings and status |
| --- | --- |
| Convert images (`convert`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed) |
| Compress images (`compress`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed) |
| Resize images (`resize`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed) |
| Crop images (`crop`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed). Compact steppers pushed the unit under the box (fixed). Unit beside compact steppers (fixed) |
| Rotate and flip (`rotate`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed). "Flip ↔ / ↕" reworded to "Flip left to right / top to bottom" (fixed) |
| Adjust colours (`adjust`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed). Long panel; scrolls under the fixed output buttons (kept) |
| Enhance images (`enhance`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed). Long panel; scrolls under the fixed output buttons (kept) |
| Watermark images (`watermark`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed). Missing text shown as a red error before anything was typed; now a hint, and the box has an example (fixed) |
| Canvas and borders (`canvas`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed). Compact steppers pushed the unit under the box (fixed). Unit beside compact steppers (fixed) |
| Image metadata (`metadata`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed). "Inspect metadata" competed with the export button; now secondary (fixed) |
| Blur and redact (`redact`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed). The same "mark an area" message appeared twice, once as an error (fixed) |
| Extract colours (`palette`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Showed an output format and metadata note although it saves nothing (fixed) |
| Create icons (`icons`) | Smallest window: chosen files were a clipped strip; now a short list (fixed). Export options sat above some of the tool's own settings; now last (fixed) |
| Combine images (`combine`) | At the default window the settings and button fell below the image list; three columns now fit 1160 px (fixed). A failure appeared below the screen; it is now scrolled into view (fixed) |
| Split image (`split`) | A failure appeared below the screen; it is now scrolled into view (fixed) |
| Images to PDF (`images-pdf`) | Saved result looked unlike every other tool's (fixed). A failure is now scrolled into view (fixed) |
| Extract GIF frames (`animation`) | "Raw duration: 1200 ms" and "Disposal: keep canvas" reworded (fixed). The preview box stays empty until Preview is pressed (kept) |
| Organise PDF pages (`pdf-organize`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed) |
| Merge PDFs (`pdf-merge`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed) |
| Split PDF (`pdf-split`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed) |
| PDF to images (`pdf-images`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). File name beside the page picture broke into a narrow column; now stacks (fixed) |
| Extract PDF pages (`pdf-extract`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed) |
| Rotate PDF (`pdf-rotate`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed) |
| Compress PDF (`pdf-compress`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). File name beside the page picture broke into a narrow column; now stacks (fixed) |
| PDF properties (`pdf-properties`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). File name beside the page picture broke into a narrow column; now stacks (fixed) |
| Protect PDF (`pdf-protect`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). File name beside the page picture broke into a narrow column; now stacks (fixed) |
| Add page numbers (`pdf-number`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). Style list showed bare "3"; a line now says these are page 3 of 12 (fixed) |
| Watermark PDF (`pdf-watermark`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed) |
| Sign and add to PDF (`pdf-sign`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). Page navigation wrapped onto two lines (narrowed; may still wrap in the narrowest column) |
| Fill PDF form (`pdf-fill`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). Page navigation wrapped onto two lines (narrowed; may still wrap in the narrowest column) |
| Redact PDF (`pdf-redact`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). Page navigation wrapped onto two lines (narrowed; may still wrap in the narrowest column) |
| Headers and footers (`pdf-header-footer`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed) |
| Image watermark on PDF (`pdf-image-watermark`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). Page navigation wrapped onto two lines (narrowed; may still wrap in the narrowest column). Unstyled file picker (fixed) |
| Resize PDF pages (`pdf-resize`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). Page navigation wrapped onto two lines (narrowed; may still wrap in the narrowest column) |
| Extract PDF text (`pdf-text`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). "Save text as Plain text" reworded (fixed) |
| Crop PDF (`pdf-crop`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Unit beside compact steppers (fixed) |
| Compress PDF to a size (`pdf-target-size`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Unlock PDF (`pdf-unlock`) | Run bar over scrolled settings now casts a shadow; failures are scrolled into view (fixed). File name beside the page picture broke into a narrow column; now stacks (fixed) |
| Convert documents (`document-convert`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Combine documents (`document-merge`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Convert ebooks (`ebook-convert`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Extract embedded media (`office-media`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Convert spreadsheets (`sheet-convert`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Selected sheet tab failed contrast in dark theme (fixed) |
| Combine spreadsheets (`sheet-merge`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Selected sheet tab failed contrast in dark theme (fixed) |
| Edit a table (`sheet-edit`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Selected sheet tab failed contrast in dark theme (fixed) |
| Merge CSV files (`csv-merge`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Selected sheet tab failed contrast in dark theme (fixed) |
| Split CSV (`csv-split`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Selected sheet tab failed contrast in dark theme (fixed). Button said only "Split" / "Clean"; now names what it acts on (fixed) |
| Clean CSV (`csv-clean`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Selected sheet tab failed contrast in dark theme (fixed). Button said only "Split" / "Clean"; now names what it acts on (fixed) |
| Convert presentations (`slides-convert`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Convert data files (`data-convert`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Format or minify data (`data-format`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Fix text encoding (`text-encoding`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Base64 encode or decode (`base64`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Choosing PDFs or pictures jumped to the Data and text family and left the breadcrumb as "Choose…" (fixed) |
| Create an archive (`archive-create`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Choosing PDFs or pictures jumped to the Data and text family and left the breadcrumb as "Choose…" (fixed) |
| Extract an archive (`archive-extract`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Password placeholder was cut off (fixed) |
| Check an archive (`archive-test`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Password placeholder was cut off (fixed) |
| Convert archives (`archive-convert`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Password placeholder was cut off (fixed) |
| Convert audio (`audio-convert`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Keyboard focus on the trim / time handles is now ringed (fixed) |
| Join audio (`audio-merge`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Split audio (`audio-split`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Edit audio tags (`audio-tags`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Convert video (`video-convert`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Keyboard focus on the trim / time handles is now ringed (fixed). Unit beside compact steppers (fixed) |
| Split video (`video-split`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Keyboard focus on the trim / time handles is now ringed (fixed) |
| Join videos (`video-merge`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Keyboard focus on the trim / time handles is now ringed (fixed) |
| Edit a GIF (`video-gif-edit`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Video to pictures (`video-frames`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Keyboard focus on the trim / time handles is now ringed (fixed) |
| Video to audio (`video-audio`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Keyboard focus on the trim / time handles is now ringed (fixed) |
| Remove sound from video (`video-mute`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Keyboard focus on the trim / time handles is now ringed (fixed) |
| Add audio to video (`video-add-audio`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Remove media metadata (`media-strip`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Verify a file (`checksum`) | Older heading style, unlike other tools (kept) |
| Checksum manifest (`file-hashes`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Choosing PDFs or pictures jumped to the Data and text family and left the breadcrumb as "Choose…" (fixed) |
| Verify a checksum list (`hash-verify`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Find duplicates (`duplicates`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Choosing PDFs or pictures jumped to the Data and text family and left the breadcrumb as "Choose…" (fixed) |
| Compare files (`file-compare`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Choosing PDFs or pictures jumped to the Data and text family and left the breadcrumb as "Choose…" (fixed) |
| Rename files (`batch-rename`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Choosing PDFs or pictures jumped to the Data and text family and left the breadcrumb as "Choose…" (fixed) |
| File information (`file-report`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Choosing PDFs or pictures jumped to the Data and text family and left the breadcrumb as "Choose…" (fixed) |
| Split a file (`file-split`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Button said only "Split" / "Clean"; now names what it acts on (fixed). Choosing PDFs or pictures jumped to the Data and text family and left the breadcrumb as "Choose…" (fixed) |
| Make QR codes (`qr-create`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed). Own start screen: nothing showed while files hovered, the text box was narrow and the save buttons sat below the default window (fixed) |
| Read QR codes (`qr-read`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Join file parts (`file-join`) | File picker above the preview had no spacing; long previews are capped; result names have a tooltip; failures are scrolled into view (fixed) |
| Make barcodes (`barcode-create`) | Start card: narrow text box, barcode type jammed against its label, save buttons below the default window; full-width fields and a shorter card now (fixed). Long barcode names were cut off in the settings panel; the list is now below its label (fixed). "Size" before choosing and "Width" after; "Width" in both (fixed) |
| Read barcodes (`barcode-read`) | No change needed |
| Convert subtitles (`subtitle-convert`) | No change needed |
| Extract subtitles (`subtitle-extract`) | No change needed |
| Add subtitles to video (`subtitle-add`) | No change needed. The long name is shortened in the breadcrumb at the smallest window |
| Repair PDF (`pdf-repair`) | Button said only "Repair"; now "Repair PDF" (fixed) |

## Not verified

- Anything needing a native window: real drag and drop, file and folder choosers,
  native zoom and interface scale, window chrome, the packaged WebKit/WebView2
  rendering, real media playback (`filewirl-media`), Word/slide layout previews and
  what any tool actually saves.
- Error and progress wording from the engine: the doubles send their own.
- Screenshots were read as contact sheets and not one at a time. Every tool was
  read loaded at the default size; dark, smallest-window, progress, failure and
  success states were read for a sample of each screen type, and otherwise rest on
  the automated checks.
- WebKit here is Playwright's build, not the WebView2 or macOS web view that ships.
