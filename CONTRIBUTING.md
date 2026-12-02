# Contributing

Filewirl welcomes focused fixes, reproducible bug reports and small improvements to verified tools. Discuss broad changes in an issue before adding dependencies or new formats.

Use the Rust toolchain declared in `rust-toolchain.toml`:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release -p filewirl-cli
node scripts/check-website.mjs
```

On macOS, install the Command Line Tools (`xcode-select --install`) and the pinned Rust toolchain, then run:

```sh
scripts/test-macos.sh
scripts/build-macos.sh ../filewirl-build
open ../filewirl-build/Filewirl.app
```

Choose a fresh build directory outside the checkout. The bundle is ad-hoc signed for local development, not notarized or ready for redistribution. Use **Choose images…** in the menu bar, or the Finder **Transform with Filewirl** Service when registered by macOS. Shift-drag is experimental and off by default; it still needs native gesture acceptance testing. macOS may ask for access to protected folders. Grant access through the normal OS dialog or choose files through the file chooser.

To include the on-demand Studio workspace, also install Node.js 22.12 or newer:

```sh
scripts/build-desktop-macos.sh ../filewirl-desktop-build
open ../filewirl-desktop-build/Filewirl.app
```

Choose **Open Studio** from the menu bar. Studio uses a native image chooser and a separate workspace for previews, batch results and image settings. Closing Studio ends its process; closing during processing requests cancellation first. Its native integration has been exercised on Apple silicon macOS; Windows/Linux GUI builds and distribution signing remain unverified. `scripts/build-studio-macos.sh` builds a standalone development Studio instead.

With Pillow installed and a GUI session available, `python3 scripts/check-studio.py ../filewirl-desktop-build/Filewirl.app` checks real menu-to-Studio IPC, PNG/JPEG batch outputs, cancellation and close during encoding. PNG pixels must match independently; JPEG-derived WebP must match a PNG reference from the same decoder. Fixtures and receipts use a temporary directory. Native chooser permissions and assistive technology still require interactive acceptance.

The optional PDF page tools currently require macOS. Build the pinned qpdf,
OpenSSL and JPEG sources with Python 3.12+, CMake, Perl, make and pkg-config:

```sh
python3 scripts/build-pdf-engine-macos.py ../filewirl-pdf-engine
scripts/build-desktop-macos.sh ../filewirl-pdf-desktop ../filewirl-pdf-engine/qpdf-12.4.2
python3 scripts/check-pdf-macos.py ../filewirl-pdf-desktop/Filewirl.app
```

The engine builder verifies source hashes and requires the upstream tests to
pass. `--cache DIRECTORY --offline` reuses verified source archives. The PDF
workspace appears only when its bundled engine validates. Checks exercise real
Studio IPC, page selection/order, rotation, metadata, page boxes, rendered page
pixels, collisions, unsupported structures and cancellation. `--worker-only`
skips GUI smoke cases for headless CI. These are development bundles, not
installers; Windows/Linux PDF adapters remain unimplemented.

The website is buildless: `python3 -m http.server 4173 --directory website`.

Preserve inputs, validate real outputs and test collision/cancellation paths. Claims about native integration, accessibility and performance need separate runtime evidence. Add only operations the installed engine can actually execute. See the [implemented architecture](docs/architecture.md).

Keep pull requests focused and review staged files for credentials, local paths and temporary artifacts. Include dependency licenses and required notices with dependency changes. Original software contributions are Apache-2.0; [branding](assets/BRANDING.md) has separate terms.

The website catalogue and availability live in `website/features.json`; platform artifacts live in `website/downloads.json`. Mark working source routes only after processing verification, and add installer links only after checking the release, version and SHA-256. The website itself stays buildless.

Browser regression checks use development-only tooling:

```sh
npm ci --prefix website --ignore-scripts
cd website
npx playwright install chromium
npm test
```

`FILEWIRL_CHROMIUM` may point to an existing Chrome/Chromium executable. Browser checks cover complete-file dragging, touch/keyboard controls, both themes, saved/system appearance, catalogue filtering, downloads and automated accessibility.
