# Previously deferred tools: decisions

Re-evaluated on 2026-12-17 against the standing rules: fully offline,
lightweight, maintained and permissively licensed dependencies (`deny.toml`),
no AI, no GPU, no cloud. A tool that adds too much complexity, risk or size is
not forced in.

## Summary

| Candidate | Decision |
| --- | --- |
| Barcode creation and reading | Built |
| Subtitle convert, shift, extract, add | Built |
| PDF repair | Built, with limits stated to the person |
| Offline OCR | Rejected under the no-AI rule |
| PDF/A conversion | Deferred: no way to verify conformance here |
| Certificate-based PDF signing | Deferred: private-key handling and dependency risk |
| Digital signature validation | Deferred: cannot yet be honest about trust |
| Burning subtitles into the picture | Deferred: needs a text renderer in the media engine |

## Built

### Size

Release CLI on macOS arm64, same base commit with and without the six tools:
27,798,016 to 30,208,224 bytes, plus 2,410,208 bytes (2.30 MiB, 8.7 %). The
installed Studio app was not rebuilt or measured. The media engine is
unchanged.

### Barcodes (`barcode-create`, `barcode-read`)

Dependency: `rxing` 0.9.4 (Apache-2.0, a maintained port of ZXing), default
features off.

- Creates Code 128, Code 39, EAN-13, EAN-8, UPC-A, ITF, Data Matrix and PDF417
  as PNG or SVG. Check digits are calculated or verified. Every code is read
  back before it is saved.
- Verified with decoders other than `rxing`: an EAN-13 reader written for the
  tests, and Apple's Vision framework on this Mac for all eight PNG kinds and
  one SVG (rendered by `sips`). Vision reports UPC-A as EAN-13 with a leading
  zero, which is the same symbol.
- Limits: reading depends on a sharp, fairly straight picture; camera photos at
  an angle or with glare were not tested. No printed text under Data Matrix or
  PDF417. Physical printing and hardware scanners were not tested.

### Subtitles (`subtitle-convert`, `subtitle-extract`, `subtitle-add`)

No new dependency: parsing is Filewirl's own; video work uses the existing
media engine.

- SRT, WebVTT and ASS/SSA, with timing shift and legacy text encodings. ASS to
  ASS keeps styling; converting away from ASS keeps words and timing only, and
  says so.
- Adding copies picture and sound without re-encoding. Studio offers MKV and
  WebM: the bundled engine has no MP4 (`mov_text`) subtitle encoder. MP4/MOV
  work only with an installed FFmpeg.
- Extracting reads text tracks. The bundled engine cannot read `mov_text`, the
  usual MP4 kind, and says so. Picture subtitles (disc, broadcast) cannot be
  turned into text.

### PDF repair (`pdf-repair`)

No new dependency (`lopdf`, `hayro`).

- Rebuilds a lost or wrong index, finds surviving pages when the page list is
  gone, and writes a new file beside the untouched original.
- Reports how many pages came back, pages with missing content, fonts or
  pictures, damaged compressed data, replaced page sizes and possible page
  order changes.
- Limits: it cannot recreate lost bytes. A file cut off part-way can give back
  pages that look blank because their fonts or content were in the lost part;
  the result warns about missing fonts or pictures. Damage inside a picture or
  font that still unpacks is not detected. Tested on made-to-order damage
  (lost index, truncation, destroyed page list, overwritten bytes), not on a
  corpus of files damaged in real use. Up to 512 MB.

## Not built

### Offline OCR

Rejected. Tesseract 5 and `ocrs` recognise text with trained neural models, and
so do the operating-system engines (Apple Vision, Windows.Media.Ocr). That is
AI, which the owner's rules exclude. The system engines would also add separate
native bridges, have no equivalent on Linux, and give different results on each
platform. Revisit only if the owner changes the rule.

### PDF/A conversion

Deferred. Converting an arbitrary PDF means embedding every font, adding output
colour profiles, removing forbidden features and then proving conformance. No
Rust validator was found; the reference validator, veraPDF, is a Java program.
`krilla` (MIT/Apache-2.0) writes new PDFs but does not convert existing ones.
Without validation Filewirl could not truthfully call an output PDF/A.

### Certificate-based PDF signing

Deferred. It means loading a person's private key and producing CMS signatures
with correct PDF byte ranges, and users would reasonably expect timestamps and
long-term validation, which need a network. The `rsa` crate carries advisory
RUSTSEC-2023-0071 (timing side channel). The `cms` crate's 0.3 line is a release
candidate. The visual signature tool stays, labelled as not a certificate
signature.

### Digital signature validation

Deferred. Checking that signed bytes are unchanged is possible offline, but
"valid" also implies a trusted certificate chain, revocation status and a
trusted time. These need a maintained trust list and often the network.
PDF-specific attacks through later incremental updates need careful analysis.
A partial check labelled as validation could mislead. It would also add an
X.509, RSA and elliptic-curve stack; its size was not measured. Editing tools
already warn that they invalidate an existing signature.

### Burning subtitles into the picture

Deferred. It needs a text renderer (libass and FreeType) in the media engine
and re-encoding the video.
