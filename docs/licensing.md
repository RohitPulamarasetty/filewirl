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

## Font naming check: Filewirl Sans (14 December 2026)

Mona Sans declares one Reserved Font Name, "Mona", in the first line of its
licence (`assets/fonts/OFL.txt`). The OFL forbids a modified version from
using a Reserved Font Name. `assets/fonts/filewirl-sans.ttf` was read with
fontTools: family, full, PostScript, unique-ID, typographic-family and
variable-font instance names (name IDs 1, 3, 4, 6, 16, 17, 25 and the 256 and
higher axis and instance names) all say "Filewirl Sans" or "FilewirlSans...",
and the only place "Mona" survives in the file is the copyright and licence
text (name IDs 0 and 13), which the OFL requires to be kept. The font is
distributed with the OFL text and the original copyright line, is not sold on
its own, and `scripts/build-watermark-font.py` reproduces the rename. So the
reserved-name rule is met as far as a technical read can tell. Whether the
new name is free of trademark conflicts, and whether upstream agrees with the
reading, were not examined and need no action unless a claim arrives.

## Known past defect

The Windows and Linux installers of 0.3.0 to 0.4.1 shipped without the three
notice inventories, so Studio could not show third-party licences there and the
attribution terms above were not met for those downloads. Installers from 0.6.0
include them, and the affected releases have been withdrawn.
