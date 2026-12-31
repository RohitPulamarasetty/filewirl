# Tools on each system

Made by `scripts/make-compatibility-matrix.py` from the Tool verification run of commit `090f255`. Do not edit by hand.

"Yes" means the release build of the command-line engine ran the tool on that system and another program opened the result and found what it should. It does not mean that anyone clicked through the tool in Studio or Wirl there. Platform notes are in [platforms](platforms.md), and formats in [formats and limits](capability-matrix.md).

| Tool | macOS 15, arm64 | Windows Server, x64 | Ubuntu 24.04, x64 |
| --- | --- | --- | --- |
| Convert images (`convert`) | yes | yes | yes |
| Compress images (`compress`) | yes | yes | yes |
| Resize images (`resize`) | yes | yes | yes |
| Crop images (`crop`) | yes | yes | yes |
| Rotate and flip (`rotate`) | yes | yes | yes |
| Adjust colours (`adjust`) | yes | yes | yes |
| Enhance images (`enhance`) | yes | yes | yes |
| Watermark images (`watermark`) | yes | yes | yes |
| Canvas and borders (`canvas`) | yes | yes | yes |
| Image metadata (`metadata`) | yes | yes | yes |
| Blur and redact (`redact`) | yes | yes | yes |
| Extract colours (`palette`) | yes | yes | yes |
| Create icons (`icons`) | yes | yes | yes |
| Combine images (`combine`) | yes | yes | yes |
| Split image (`split`) | yes | yes | yes |
| Images to PDF (`images-pdf`) | yes | yes | yes |
| Extract GIF frames (`animation`) | yes | yes | yes |
| Organise PDF pages (`pdf-organize`) | yes | yes | yes |
| Merge PDFs (`pdf-merge`) | yes | yes | yes |
| Split PDF (`pdf-split`) | yes | yes | yes |
| PDF to images (`pdf-images`) | yes | yes | yes |
| Extract PDF pages (`pdf-extract`) | yes | yes | yes |
| Rotate PDF (`pdf-rotate`) | yes | yes | yes |
| Compress PDF (`pdf-compress`) | yes | yes | yes |
| PDF properties (`pdf-properties`) | yes | yes | yes |
| Protect PDF (`pdf-protect`) | yes | yes | yes |
| Add page numbers (`pdf-number`) | yes | yes | yes |
| Watermark PDF (`pdf-watermark`) | yes | yes | yes |
| Sign and add to PDF (`pdf-sign`) | yes | yes | yes |
| Fill PDF form (`pdf-fill`) | yes | yes | yes |
| Redact PDF (`pdf-redact`) | yes | yes | yes |
| Headers and footers (`pdf-header-footer`) | yes | yes | yes |
| Image watermark on PDF (`pdf-image-watermark`) | yes | yes | yes |
| Resize PDF pages (`pdf-resize`) | yes | yes | yes |
| Extract PDF text (`pdf-text`) | yes | yes | yes |
| Pages per sheet (`pdf-sheets`) | yes | yes | yes |
| Read text in scans (`ocr`) | yes | yes | yes |
| Crop PDF (`pdf-crop`) | yes | yes | yes |
| Compress PDF to a size (`pdf-target-size`) | yes | yes | yes |
| Unlock PDF (`pdf-unlock`) | yes | yes | yes |
| Convert documents (`document-convert`) | yes | yes | yes |
| Combine documents (`document-merge`) | yes | yes | yes |
| Convert ebooks (`ebook-convert`) | yes | yes | yes |
| Extract embedded media (`office-media`) | yes | yes | yes |
| Convert spreadsheets (`sheet-convert`) | yes | yes | yes |
| Combine spreadsheets (`sheet-merge`) | yes | yes | yes |
| Edit a table (`sheet-edit`) | yes | yes | yes |
| Merge CSV files (`csv-merge`) | yes | yes | yes |
| Split CSV (`csv-split`) | yes | yes | yes |
| Clean CSV (`csv-clean`) | yes | yes | yes |
| Convert presentations (`slides-convert`) | yes | yes | yes |
| Convert data files (`data-convert`) | yes | yes | yes |
| Format or minify data (`data-format`) | yes | yes | yes |
| Fix text encoding (`text-encoding`) | yes | yes | yes |
| Base64 encode or decode (`base64`) | yes | yes | yes |
| Create an archive (`archive-create`) | yes | yes | yes |
| Extract an archive (`archive-extract`) | yes | yes | yes |
| Check an archive (`archive-test`) | yes | yes | yes |
| Convert archives (`archive-convert`) | yes | yes | yes |
| Convert audio (`audio-convert`) | yes | yes | yes |
| Join audio (`audio-merge`) | yes | yes | yes |
| Split audio (`audio-split`) | yes | yes | yes |
| Edit audio tags (`audio-tags`) | yes | yes | yes |
| Convert video (`video-convert`) | yes | yes | yes |
| Split video (`video-split`) | yes | yes | yes |
| Join videos (`video-merge`) | yes | yes | yes |
| Edit a GIF (`video-gif-edit`) | yes | yes | yes |
| Video to pictures (`video-frames`) | yes | yes | yes |
| Video to audio (`video-audio`) | yes | yes | yes |
| Remove sound from video (`video-mute`) | yes | yes | yes |
| Add audio to video (`video-add-audio`) | yes | yes | yes |
| Remove media metadata (`media-strip`) | yes | yes | yes |
| Verify a file (`checksum`) | yes | yes | yes |
| Checksum manifest (`file-hashes`) | yes | yes | yes |
| Verify a checksum list (`hash-verify`) | yes | yes | yes |
| Find duplicates (`duplicates`) | yes | yes | yes |
| Compare files (`file-compare`) | yes | yes | yes |
| Rename files (`batch-rename`) | yes | yes | yes |
| File information (`file-report`) | yes | yes | yes |
| Split a file (`file-split`) | yes | yes | yes |
| Make QR codes (`qr-create`) | yes | yes | yes |
| Read QR codes (`qr-read`) | yes | yes | yes |
| Make barcodes (`barcode-create`) | yes | yes | yes |
| Read barcodes (`barcode-read`) | yes | yes | yes |
| Convert subtitles (`subtitle-convert`) | yes | yes | yes |
| Extract subtitles (`subtitle-extract`) | yes | yes | yes |
| Add subtitles to video (`subtitle-add`) | yes | yes | yes |
| Repair PDF (`pdf-repair`) | yes | yes | yes |
| Join file parts (`file-join`) | yes | yes | yes |

- macOS 15, arm64: 89 of 89 tools; 224 of 227 settings checks passed, 0 failed, 3 not run.
  - Not run: audio-convert, channels / sample-rate / bitrate with Windows' own AAC encoder (Windows only)
  - Not run: video-convert, MP4 video-bitrate with Windows' own encoder (Windows only)
  - Not run: convert, jxl output read by libjxl (neither pillow-jxl-plugin nor djxl (libjxl) is installed)
- Windows Server, x64: 89 of 89 tools; 213 of 227 settings checks passed, 0 failed, 14 not run.
  - Not run: audio-convert, to m4a / aac / alac / aiff / caf (macOS system encoders) + bitrate (this computer has no system media engine (macOS or Windows only))
  - Not run: audio-convert, start / end / speed / channels / sample-rate / gain-db with m4a output (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, preset (system engine, MP4 / MOV / M4V) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, start / end (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, mute / rotate / flip / crop / fps / bitrate / aspect / quality to MP4 (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-frames / video-audio / video-mute, MP4 input on macOS (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, WebM, MKV, AVI to MP4, MOV, M4V (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, crop, rotate, flip, aspect, fps, mute, start / end on a WebM saved as MP4 (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, MP4 from a WebM with the 480p preset (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-split, MP4, MOV, M4V parts (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-merge, MP4, MOV, M4V (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, HEVC stored as hev1 (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: convert, jxl output read by libjxl (neither pillow-jxl-plugin nor djxl (libjxl) is installed)
  - Not run: convert, heic output read by libheif and macOS ImageIO (no HEIC encoder on this machine)
- Ubuntu 24.04, x64: 89 of 89 tools; 213 of 227 settings checks passed, 0 failed, 14 not run.
  - Not run: audio-convert, to m4a / aac / alac / aiff / caf (macOS system encoders) + bitrate (this computer has no system media engine (macOS or Windows only))
  - Not run: audio-convert, channels / sample-rate / bitrate with Windows' own AAC encoder (Windows only)
  - Not run: audio-convert, start / end / speed / channels / sample-rate / gain-db with m4a output (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, preset (system engine, MP4 / MOV / M4V) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, start / end (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, mute / rotate / flip / crop / fps / bitrate / aspect / quality to MP4 (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-frames / video-audio / video-mute, MP4 input on macOS (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, WebM, MKV, AVI to MP4, MOV, M4V (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, crop, rotate, flip, aspect, fps, mute, start / end on a WebM saved as MP4 (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, MP4 from a WebM with the 480p preset (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-split, MP4, MOV, M4V parts (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-merge, MP4, MOV, M4V (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, HEVC stored as hev1 (system engine) (this computer has no system media engine (macOS or Windows only))
  - Not run: video-convert, MP4 video-bitrate with Windows' own encoder (Windows only)
