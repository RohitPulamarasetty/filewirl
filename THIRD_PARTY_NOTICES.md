# Third-party notices

The supplied Filewirl logo and its derivatives are governed by the [branding policy](assets/BRANDING.md), separately from the software license. Original website code and SVG compositions are Apache-2.0. Font outlines and third-party marks retain their respective terms.

| Component | Copyright / source | License |
| --- | --- | --- |
| Mona Sans variable font and artwork outlines | Copyright 2022 The Mona Sans Project Authors; [GitHub / Degarism source](https://github.com/github/mona-sans/tree/4bc6ba8b354c36b4fb66d32cd67b4c1f2beb0a06). The original font is self-hosted without modification. | [SIL OFL 1.1](website/assets/fonts/MonaSans-OFL.txt) |
| Apple, Windows 11, Linux and GitHub icons | [Simple Icons 11.15.0](https://github.com/simple-icons/simple-icons/tree/0af835e2949a9222965522780e5e0810d3c53382). Used to identify their respective platforms and repository links. | [CC0 1.0](website/assets/icons/LICENSE.txt) |

Platform and GitHub marks belong to their respective owners; their inclusion does not imply endorsement. The CC0 dedication does not grant trademark rights.

The Rust core and CLI dependencies are pinned in `Cargo.lock`. Their complete license texts, copyright notices and Rust runtime notices are retained in [RUST-NOTICES.txt](assets/licenses/RUST-NOTICES.txt). This includes the exact image codecs and their build dependencies. Default builds include no optional external processing engine or AI model.

The website’s Earth sample uses NASA’s Apollo 17 photograph, with the [public-domain transparent edition by Cody escouade delta](https://commons.wikimedia.org/wiki/File:The_Earth_seen_from_Apollo_17_with_transparent_background.png). NASA / Apollo 17 retains the photographic credit. The supplied transparent PNG is used without further retouching; resized and transformed demo outputs were generated with Filewirl. [NASA’s media usage terms](https://www.nasa.gov/nasa-brand-center/images-and-media/) apply without implied endorsement. The image is not claimed as original Filewirl artwork.

Website browser checks use pinned development-only Playwright (Apache-2.0) and axe-core/playwright (MPL-2.0) packages. They are not included in the static website or desktop bundles; their upstream licenses accompany their npm distributions.

Studio pins its Rust resolution in `apps/studio/src-tauri/Cargo.lock` and frontend resolution in `apps/studio/package-lock.json`. [Studio Rust notices](assets/licenses/STUDIO-RUST-NOTICES.txt) retain license/copyright texts and exact source links for unmodified MPL-2.0 components. [Frontend notices](assets/licenses/STUDIO-WEB-NOTICES.txt) cover Svelte, Tauri API code, loading helpers and the unmodified Mona Sans font. Development bundles include these notices alongside the core/worker notices, and Studio’s About dialog can display them. System webviews remain platform-provided components; no WebView2, WebKitGTK installer, AI model is bundled by default.

The optional macOS PDF pack is built from the exact sources and hashes in
[the source registry](assets/engines/qpdf-sources.json): qpdf 12.4.2 (Apache-2.0),
OpenSSL 3.5.10 (Apache-2.0) and libjpeg-turbo 3.2.0 (its IJG, BSD-style and zlib
terms). These remain the work of their respective authors. The builder copies
the complete upstream license, notice and attribution texts into the pack;
`PDF-NOTICES.txt` accompanies both the assembled desktop and Studio bundles
and is available through About. Source-building scripts do not include vendor
binaries in this repository. System zlib and PDFKit are platform components.
