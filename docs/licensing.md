# Licensing

Filewirl's own code is Apache-2.0, copyright Rohit Kumar Pulamarasetty. The logo is not covered by that licence; see [branding](../assets/BRANDING.md). Everything else keeps its own licence, listed in the [third-party notices](../THIRD_PARTY_NOTICES.md) and the [component list](../assets/licenses/sbom.cdx.json).

| Licence | Where | What a release has to do |
| --- | --- | --- |
| MIT, BSD, ISC, Zlib, Unicode, NCSA, bzip2 | Most Rust and npm code | Include the copyright and licence text |
| Apache-2.0 | Many crates, docx-preview | Include the text and any NOTICE, and state changes |
| MPL-2.0 | symphonia, avif-parse, cssparser, selectors and a few helpers | Include the notice and link the source. Changes to those files stay MPL |
| OFL-1.1 | Mona Sans, Geist, Filewirl Sans | Include the licence. A modified font can't use a reserved name |
| LGPL-2.x | FFmpeg and LAME, only inside `filewirl-media` | Include the texts, publish the source, keep the program replaceable |
| CC0 | Simple Icons platform marks | Nothing, though the marks remain trademarks |

No GPL, AGPL or SSPL code is used. Where a library offers a choice (JSZip, r-efi), Filewirl takes the permissive one. `scripts/make-sbom.py` fails on a licence outside the allowed list.

Filewirl Sans is Mona Sans with a new name and container, because the font licence reserves the name "Mona". `scripts/build-watermark-font.py` rebuilds it.

## When dependencies change

Regenerate the component list and the notices, and commit them with the change:

```sh
python3 scripts/make-sbom.py
python3 scripts/collect-notices.py
python3 scripts/collect-notices.py --manifest-path apps/studio/src-tauri/Cargo.toml --output assets/licenses/STUDIO-RUST-NOTICES.txt
python3 scripts/collect-web-notices.py
```

CI runs the same scripts with `--check`. A new font, icon or picture needs its source recorded in the notices.
