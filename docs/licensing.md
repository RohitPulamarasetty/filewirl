# Licensing and redistribution

A technical review by the project, dated 10 December 2026. It is not legal
advice, no lawyer has reviewed it, and it does not clear Filewirl of any claim.

## What is whose

- Filewirl's own code: Apache-2.0, copyright Rohit Kumar Pulamarasetty.
- The Filewirl logo and its derivatives: not licensed with the code
  ([branding](../assets/BRANDING.md)).
- Everything else keeps its own licence
  ([notices](../THIRD_PARTY_NOTICES.md), [bill of materials](../assets/licenses/sbom.cdx.json)).

## Dependencies

| Licence family | Where | What it asks of a release |
| --- | --- | --- |
| MIT, BSD, ISC, Zlib, Unicode, NCSA, bzip2 | Most Rust and npm code | Ship the copyright and licence text |
| Apache-2.0 | Many crates, docx-preview | Ship the text and any NOTICE; say what you changed |
| MPL-2.0 | symphonia, avif-parse, cssparser, selectors and a few helpers | Ship the notice and say where the source is; changes to those files stay MPL |
| OFL-1.1 | Mona Sans, Filewirl Sans | Ship the licence; a modified font may not use the reserved name "Mona" |
| LGPL-2.x | FFmpeg and LAME, only inside `filewirl-media` | Ship texts, publish matching source, keep the program replaceable |
| CC0 | Simple Icons platform marks | Nothing for copyright; the marks remain trademarks |

No GPL, AGPL or SSPL code is required. Where a library offers a choice that
includes GPL or LGPL (JSZip, r-efi), Filewirl takes the permissive option.
`scripts/make-sbom.py` fails on any licence outside its allowed list.

## Checklist for every release

1. `scripts/make-sbom.py --check`.
2. `scripts/collect-notices.py --check` (both manifests, see below) and
   `scripts/collect-web-notices.py --check`.
3. Installers contain `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md`,
   `BRANDING.md`, the three notice inventories and `media-licenses/`.
4. The release carries `media-engine-sources.tar.gz` beside the installers.
5. The media engine is the `open` profile (`licenses/PROFILE.txt`).
6. No new font, icon, picture or sample without a recorded source.

```bash
python3 scripts/collect-notices.py
```

```bash
python3 scripts/collect-notices.py --manifest-path apps/studio/src-tauri/Cargo.toml --output assets/licenses/STUDIO-RUST-NOTICES.txt
```

## Known past defect

The Windows and Linux installers of 0.3.0 to 0.4.1 shipped without the three
notice inventories, so Studio could not show third-party licences there and the
attribution terms above were not met for those downloads. The packaging is
fixed. Replacing or withdrawing the old downloads is the owner's decision; the
smallest remedy is a new release that includes the notices, and a note on the
old release pages linking to this repository's notice files.

## Patents and other open questions

Copyright licences do not grant patent rights beyond what each says.

| Question | Position | Ask a lawyer before |
| --- | --- | --- |
| VP8/VP9 patent pools (Sisvel) claim rights Google's grant does not cover | Accepted by the owner for previews | Any commercial distribution or a large launch |
| MP3, Opus, FLAC, Vorbis | Patents expired or royalty-free grants | Not needed in the ordinary course |
| H.264, HEVC; AAC encoding | Not distributed; macOS and HEIC use the operating system's codecs | Ever shipping the `extended` engine |
| AAC-LC decoding | **Distributed on every platform**: the engine compiles in Symphonia's decoder (this table used to say otherwise). The media engine itself has none | A large public launch |
| AV1 (AVIF) | AOMedia Patent License 1.0 retained in notices | Commercial distribution |
| QR Code | Open standard; "QR Code" is a DENSO WAVE trademark | Using the term in a product name |
| "Filewirl" name and logo | No trademark search or registration is recorded | A large public launch |
| Logo, photograph and website artwork | Supplied by the owner; origin is the owner's to confirm | A large public launch |
| Apple, Windows, Linux, GitHub marks | Used only to name platforms | Using them any other way |

More detail on the engine: [media redistribution review](media-redistribution-review.md).
