# Third-party notices

The supplied Filewirl logo and its derivatives are governed by the [branding policy](assets/BRANDING.md), separately from the software license. Original website code and SVG compositions are Apache-2.0. Font outlines and third-party marks retain their respective terms.

| Component | Copyright / source | License |
| --- | --- | --- |
| Mona Sans variable font and artwork outlines | Copyright 2022 The Mona Sans Project Authors; [GitHub / Degarism source](https://github.com/github/mona-sans/tree/4bc6ba8b354c36b4fb66d32cd67b4c1f2beb0a06). The original font is self-hosted without modification. | [SIL OFL 1.1](website/assets/fonts/MonaSans-OFL.txt) |
| Filewirl Sans watermark font | A renamed TTF derivative of the pinned Mona Sans font; family/container changes only, with original outlines and metrics retained. | [SIL OFL 1.1](assets/fonts/OFL.txt) |
| Geist and Geist Mono variable fonts (Studio interface) | Copyright 2024 The Geist Project Authors; [vercel/geist-font](https://github.com/vercel/geist-font), self-hosted unmodified through the `@fontsource-variable/geist` and `@fontsource-variable/geist-mono` packages. | [SIL OFL 1.1](assets/licenses/STUDIO-WEB-NOTICES.txt) |
| Apple, Windows 11, Linux and GitHub icons | [Simple Icons 11.15.0](https://github.com/simple-icons/simple-icons/tree/0af835e2949a9222965522780e5e0810d3c53382). Used to identify their respective platforms and repository links. | [CC0 1.0](website/assets/icons/LICENSE.txt) |

Platform and GitHub marks belong to their respective owners; their inclusion does not imply endorsement. The CC0 dedication does not grant trademark rights.

The Rust core and CLI dependencies are pinned in `Cargo.lock`. Their complete license texts, copyright notices and Rust runtime notices are retained in [RUST-NOTICES.txt](assets/licenses/RUST-NOTICES.txt). This includes the exact image codecs and their build dependencies. Two separate programs come with Filewirl, both described below: the media engine and, on Linux, the text reader, whose English model is the only trained model distributed.

The website’s Earth sample uses NASA’s Apollo 17 photograph, with the [public-domain transparent edition by Cody escouade delta](https://commons.wikimedia.org/wiki/File:The_Earth_seen_from_Apollo_17_with_transparent_background.png). NASA / Apollo 17 retains the photographic credit. The supplied transparent PNG is used without further retouching; resized and transformed demo outputs were generated with Filewirl. [NASA’s media usage terms](https://www.nasa.gov/nasa-brand-center/images-and-media/) apply without implied endorsement. The image is not claimed as original Filewirl artwork.

Website browser checks use pinned development-only Playwright (Apache-2.0) and axe-core/playwright (MPL-2.0) packages. They are not included in the static website or desktop bundles; their upstream licenses accompany their npm distributions.

Studio draws Word previews with docx-preview 0.4.1 (Apache-2.0) and JSZip 3.10.2,
which Filewirl uses under its MIT option rather than GPL-3.0.

Studio pins its Rust resolution in `apps/studio/src-tauri/Cargo.lock` and frontend resolution in `apps/studio/package-lock.json`. [Studio Rust notices](assets/licenses/STUDIO-RUST-NOTICES.txt) retain license/copyright texts and exact source links for unmodified MPL-2.0 components. [Frontend notices](assets/licenses/STUDIO-WEB-NOTICES.txt) cover Svelte, Tauri API code, loading helpers and the unmodified Mona Sans font. Development bundles include these notices alongside the core/worker notices, and Studio’s About dialog can display them. System webviews remain platform-provided components; no WebView2, WebKitGTK installer, external conversion engine or AI model is bundled.

GIF processing uses the exact `gif` and `color_quant` versions recorded in the Rust inventories. The full MIT texts and `color_quant` source notices, including Anthony Dekker’s NeuQuant grant, are retained there. The [GIF format acknowledgement](assets/licenses/GIF-FORMAT-NOTICE.txt) is included in both packaged Rust notice files.

Explicit lossy WebP encoding uses libwebp 1.5.0, statically built from the exact
`libwebp-sys2` packages in both lockfiles. The BSD license, patent grant, C source
copyright notices and binding/build-script license texts are included in both
Rust inventories. Default lossless encoding continues to use the Rust codec.

Static SVG input uses resvg/usvg 0.48.1 under their MIT license option, with
tiny-skia and bounded XML/font support from the exact lockfile resolution. All
required transitive license texts are retained in both Rust inventories. System
font discovery and external SVG image loading are disabled. Filewirl Sans retains
its OFL terms when used for SVG text as well as watermarks.

Modern image input uses pure-Rust decoders: avif-decode 3.0.0 (BSD-3-Clause)
with avif-parse 2.1.0 (MPL-2.0) and rav1d 1.1.0 (BSD-2-Clause) for AVIF,
jxl-oxide 0.12.6 (MIT OR Apache-2.0) for JPEG XL and hayro-jpeg2000 0.5.0
(MIT OR Apache-2.0) for JPEG 2000. Their exact transitive notices, including
imgref and to_method under CC0, are retained in both Rust inventories. Building
rav1d's optional x86 assembly needs NASM; Apple silicon builds need nothing extra.

AVIF output uses ravif 0.13.0 (BSD-3-Clause) with the rav1e 0.8.1 AV1 encoder
(BSD-2-Clause), built without assembly. rav1e's AOMedia Patent License 1.0
(its PATENTS file) is retained with its notices in both Rust inventories.
Lossless JPEG XL output uses zune-jpegxl 0.5.3 (MIT OR Apache-2.0 OR Zlib).

HEIC and HEIF decoding and encoding use the operating system's own codec
(ImageIO on macOS). No HEVC decoder or encoder is bundled or distributed
with Filewirl. H.264 and HEVC video are likewise opened and written only
through the operating system (Apple's converter on macOS; Windows Media
Foundation, called through the `windows` crate 0.62.2, MIT OR Apache-2.0) or an
FFmpeg program the person has installed themselves. Filewirl does not ship,
download or modify that program.

Image-to-PDF creation uses lopdf 0.48.0 under MIT, with default features disabled.
Its pinned transitive dependencies, including encoding_rs's additional BSD terms,
retain their full notices in both Rust inventories. The PDFKit acceptance probe
is a development-only test and is not distributed in application bundles.

Documents, spreadsheets, data, archives and audio use pure-Rust libraries under
their MIT, Apache-2.0 or MPL-2.0 options: zip 9.9.0 with flate2, tar 0.4.46,
csv 1.4.0, calamine 0.39.0, rust_xlsxwriter 0.105.0, serde_yaml_ng 0.10.0,
toml 1.2.3, quick-xml, roxmltree, encoding_rs 0.8.44, html5ever 0.40.1,
pulldown-cmark 0.13.6 and symphonia 0.6.1 (MPL-2.0, unmodified; source links
are in the inventories). ryu is used under its Apache-2.0 option. Their exact
transitive notices are retained in both Rust inventories. PDF text uses the
standard PDF fonts, so no font files are embedded.

On macOS, AAC, Apple Lossless, AIFF and CAF encoding and MP4 re-encoding use
the system's own `afconvert` and `avconvert`.

Video and some audio formats (MP3, Opus, WebM/VP9) are written by
`filewirl-media`, a separate program installed beside Filewirl. It is a minimal
build of FFmpeg 8.1.4 (LGPL 2.1 or later) with LAME 3.100 (LGPL 2 or later),
Opus 1.5.2 (BSD) and libvpx 1.15.2 (BSD with the WebM patent grant). It is
built without GPL or non-free parts, network support, and without any H.264,
HEVC or AAC decoder or any H.264 or AAC encoder of its own. On Windows it
contains FFmpeg's `h264_mf` and `aac_mf` wrappers, which call Windows' own
Media Foundation encoders. AAC sound is decoded by symphonia 0.6.1's AAC-LC
decoder (MPL-2.0, ported from NihAV with its author's permission); that licence
covers the code, not third-party patents (see [media formats](docs/media-formats.md)).
The program is an ordinary file next to the application and can be replaced by
your own build of the same sources. The exact versions, checksums and build
recipe are in `scripts/build-media-engine.sh`; licence texts and the exact
configure line ship in the `licenses` folder beside the engine. See
`assets/licenses/MEDIA-ENGINE.md`. Corresponding source is published with every
release that contains the engine.

On Linux, text in scans is read by `filewirl-ocr`, a separate program installed
beside Filewirl. It is Tesseract 5.5.6 (Apache-2.0) with Leptonica 1.87.0
(BSD-2-Clause) and the English model from tessdata_fast (Apache-2.0). The
versions, checksums and recipe are in `scripts/build-ocr-engine.sh`; the licence
texts are in the package's `ocr-licenses` folder. See
`assets/licenses/OCR-ENGINE.md`. macOS and Windows use their own recognisers.

A machine-readable bill of materials is in
[assets/licenses/sbom.cdx.json](assets/licenses/sbom.cdx.json). The rules
are in [docs/licensing.md](docs/licensing.md).
