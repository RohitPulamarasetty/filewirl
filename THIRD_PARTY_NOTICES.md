# Third-party notices

The supplied Filewirl logo and its derivatives are governed by the [branding policy](assets/BRANDING.md), separately from the software license. Original website code and SVG compositions are Apache-2.0. Font outlines and third-party marks retain their respective terms.

| Component | Copyright / source | License |
| --- | --- | --- |
| Mona Sans variable font and artwork outlines | Copyright 2022 The Mona Sans Project Authors; [GitHub / Degarism source](https://github.com/github/mona-sans/tree/4bc6ba8b354c36b4fb66d32cd67b4c1f2beb0a06). The original font is self-hosted without modification. | [SIL OFL 1.1](website/assets/fonts/MonaSans-OFL.txt) |
| Apple, Windows 11, Linux and GitHub icons | [Simple Icons 11.15.0](https://github.com/simple-icons/simple-icons/tree/0af835e2949a9222965522780e5e0810d3c53382). Used to identify their respective platforms and repository links. | [CC0 1.0](website/assets/icons/LICENSE.txt) |

Platform and GitHub marks belong to their respective owners; their inclusion does not imply endorsement. The CC0 dedication does not grant trademark rights.

The Rust core and CLI dependencies are pinned in `Cargo.lock`. Their complete license texts, copyright notices and Rust runtime notices are retained in [RUST-NOTICES.txt](assets/licenses/RUST-NOTICES.txt). This includes the exact image codecs and their build dependencies. No optional external conversion engine or AI model is distributed.

The website’s Earth sample is NASA’s [Apollo 17 Blue Marble photograph](https://www.nasa.gov/image-article/apollo-17-blue-marble/), credited to NASA / Apollo 17. It is used as a factual file-processing example under [NASA’s media usage guidelines](https://www.nasa.gov/nasa-brand-center/images-and-media/), without implied endorsement. The source photograph was normalized to sRGB for sample preparation; resized and transformed sample outputs were generated with Filewirl. NASA imagery retains its own usage terms and is not claimed as original Filewirl artwork.

Website browser checks use pinned development-only Playwright (Apache-2.0) and axe-core/playwright (MPL-2.0) packages. They are not included in the static website or desktop bundles; their upstream licenses accompany their npm distributions.
