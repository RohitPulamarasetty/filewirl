# Third-party notices

The supplied Filewirl logo is governed by the [branding policy](assets/BRANDING.md) and is excluded from the software license. Original SVG artwork and website code are Apache-2.0; the artwork uses outlines derived from the fonts below.

| Component | Copyright / source | License |
| --- | --- | --- |
| Bricolage Grotesque (Google Fonts v9 delivery) | Copyright 2022 The Bricolage Grotesque Project Authors; [upstream](https://github.com/ateliertriay/bricolage), [Google Fonts source](https://github.com/google/fonts/tree/6ce172f74aa355ea43eb964fa4a91570a4d3064d/ofl/bricolagegrotesque) | [SIL OFL 1.1](website/assets/fonts/BricolageGrotesque-OFL.txt) |
| Instrument Serif italic (Google Fonts v5 delivery) | Copyright 2022 The Instrument Serif Project Authors; [upstream](https://github.com/Instrument/Instrument-Serif), [Google Fonts source](https://github.com/google/fonts/tree/0b58fb370093f9a9f4ff785d94405710b79de67c/ofl/instrumentserif) | [SIL OFL 1.1](website/assets/fonts/InstrumentSerif-OFL.txt) |

Fonts are self-hosted, with complete license texts retained beside the font files. The Rust processing core and CLI use the exact dependencies pinned in `Cargo.lock`. Their complete license inventory, copyright notices and Rust runtime notices are retained in [RUST-NOTICES.txt](assets/licenses/RUST-NOTICES.txt). Core dependencies include `image` (explicit JPEG/PNG/WebP features), `tempfile`, `serde`, `sha2`, `thiserror`, `clap` and `ctrlc`; their individual licenses remain applicable. No optional external conversion engine or AI model is bundled.
