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

Choose a fresh build directory outside the checkout. The bundle is ad-hoc signed for local development, not notarized or ready for redistribution. Use **Choose images…** in the menu bar, or the Finder **Transform with Filewirl** Service when registered by macOS. Drag Wirl is experimental and off by default; Settings offers Hold Shift and Automatic. It it still needs native gesture acceptance testing. macOS may ask for access to protected folders. Grant access through the normal OS dialog or choose files through the file chooser.

To include the on-demand Studio workspace, also install Node.js 22.12 or newer:

```sh
scripts/build-desktop-macos.sh ../filewirl-desktop-build
open ../filewirl-desktop-build/Filewirl.app
```

Choose **Open Studio** from the menu bar. Studio uses a native image chooser and a separate workspace for previews, batch results and image settings. Closing Studio ends its process; closing during processing requests cancellation first. Its native integration has been exercised on Apple silicon macOS; Windows/Linux GUI builds and distribution signing remain unverified. `scripts/build-studio-macos.sh` builds a standalone development Studio instead.

With Pillow installed and a GUI session available, `python3 scripts/check-studio.py ../filewirl-desktop-build/Filewirl.app` checks real menu-to-Studio IPC, PNG/JPEG batch outputs, cancellation and close during encoding. PNG pixels must match independently; JPEG-derived WebP must match a PNG reference from the same decoder. Fixtures and receipts use a temporary directory. Native chooser permissions and assistive technology still require interactive acceptance.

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

Studio’s Windows/Linux compile and unit checks use the [Tauri system prerequisites](https://v2.tauri.app/start/prerequisites/). These checks do not certify native dialogs, file-manager integration or installed application behavior; those require separate runtime testing on each platform.

### Keeping one local application

After building and testing a fresh combined desktop bundle, install it into the
user Applications folder with `python3 scripts/install-macos.py /path/to/build/Filewirl.app`.
Pass `--start-at-login` to launch the installed menu-bar host and request macOS
Login Items registration. Quit the installed copy first. The installer checks bundle identity and signatures,
stages on the destination volume, and validates the staged copy before replacement.
If replacement verification fails, it restores the previous copy.

Pass `--prune-builds /path/to/dedicated/builds --dry-run` to review old development
bundles. Remove `--dry-run` to install and delete those recognized duplicate apps
after the new copy verifies. Sources, build caches, fixtures and other applications
are preserved. The freshly built source bundle is retained for validation.

In the menu-bar Settings, enable **Start Filewirl when I log in** to register with
macOS Login Items. System approval may be required. Drag Wirl is a separate
experimental opt-in with Hold Shift and Automatic modes. The Finder Service and menu-bar chooser work without Studio.
Studio navigation supports tool search (Command/Ctrl-K), workspaces
(Command/Ctrl-1 through 4), and a remembered compact sidebar (Command/Ctrl-\).

For subsequent local updates, quit Filewirl and run
`scripts/refresh-desktop-macos.sh`. It builds in a temporary directory, runs the
native integration suite, installs the verified app in the same location, and
removes temporary bundles on exit. It requires the same native test dependencies
(Pillow, the website’s Playwright dependency and its installed Chromium). Compiler
artifacts are reused from the user cache, or an explicit `CARGO_TARGET_DIR`.

### Developer-preview disk images

From a freshly tested native combined bundle built from the same checkout, run
`scripts/build-universal-macos.sh /path/to/native/Filewirl.app /path/to/universal`.
Set `FILEWIRL_STUDIO_WEB` to that native build’s `studio/web` directory. This
compiles the other architecture and combines all three executables. It preserves
the input app and keeps the shared build cache outside the checkout. On Apple silicon, building the Intel half needs
[NASM](https://www.nasm.us/) (`brew install nasm`), which the AV1 decoder behind
AVIF support uses for its x86-64 assembly.

`python3 scripts/package-macos.py /path/to/universal/Filewirl.app /path/to/Filewirl.dmg --development`
creates a new disk image with the Applications shortcut and development notice.
It verifies both architecture slices, signatures and bundled notices, verifies
the image, and mounts it read-only to validate the packaged app before committing
without replacing an existing output. The printed JSON records its size and SHA-256.

These disk images are ad-hoc signed developer previews. They are not Developer ID
signed or notarized, and macOS may require explicit approval before opening them.
Publishing a preview must preserve that description. Windows/Linux installer
entries remain unavailable until their artifacts and native behavior are verified.

### Shared appearance and responsive checks

`website/palette.css` owns the shared graphite/silver surfaces, text colours and
blue accent. The static website imports it directly; Vite bundles it into Studio.
Keep the native Wirl palette and prepaint colours aligned when changing it.

Studio allows windows down to 360 × 480 logical pixels. Wide windows keep image
settings beside the preview; narrow windows stack them with natural scrolling.
Navigation becomes a dismissible drawer, with Escape returning keyboard focus to
the toggle. Native file processing and window close/cancellation are checked
separately from browser layout contracts.

The UI checks exercise 360/760/1160-pixel workspaces, plus resizing across
320–2560 pixels; website checks cover 320–2560 pixels in both themes. These are
layout and automated accessibility checks, not a claim that every assistive
technology or physical file-manager gesture has been tested.

`scripts/check-svg-decoder.mjs ENGINE` compares generated SVG references with
Chromium (full-raster channel tolerance 1), including transparency, gradients,
local use, clips, masks and transforms. `check-studio.py` also exercises actual
SVG IPC, trial/Save, mixed-image batches, cancellation and native Wirl output.
This does not certify arbitrary browser SVG, embedded images or font fidelity.


### Image documents and discovery checks

Run `scripts/check-image-pdf.py ENGINE --studio STUDIO_EXECUTABLE` on macOS with
Pillow available. It builds a development-only PDFKit probe, renders into an
explicit sRGB context, and checks mixed raster/SVG pages, transparency, colour,
metadata, numbering, grid ordering and separate PDFs. The optional Studio path
exercises real native tokens, layout, Create PDF, worker and cancellation/close
cleanup. Its native drop injection verifies channel plumbing, not a physical
Finder drag. Browser contracts separately check favourites, ordering/rotation,
invalid numeric settings, export controls, layout and accessibility.

After registry changes, compile the CLI and run `scripts/sync-tool-registry.py ENGINE`.
Review the generated Studio JSON. Native builds use `--check` and reject drift.
Existing per-format admission and resource bounds apply to PDF inputs as well.

The Studio UI suite also accepts `FILEWIRL_TEST_BROWSER=webkit` and
`FILEWIRL_UI_WIDTHS=760` for WebKit mouse/keyboard coverage. Chromium additionally
checks CDP touch gestures; those are deliberately skipped in WebKit. Short-window
checks require a usable crop canvas, natural scrolling and correct mapping from
discrete screen pixels into source coordinates. Pixel fields remain available for
precise selection when a fitted preview shows several source pixels per screen pixel.

## Releases and update checks

Studio can tell people about a newer release. The check is off until they turn it on in Settings › Updates or press **Check for updates** in About. It sends one anonymous request to the GitHub Releases API for this repository, compares versions the way SemVer does (`0.1.0-preview.3` is newer than `0.1.0-preview.2`, and `0.1.0` is newer than both), and opens the release page in the browser. Filewirl never downloads or installs anything by itself.

Build a release with `FILEWIRL_RELEASE` set to the tag without the `v`, so the app knows which release it is:

```sh
FILEWIRL_RELEASE=0.1.0-preview.3 scripts/build-universal-macos.sh
```

Tag it `v0.1.0-preview.3`, attach the `.dmg` and its `SHA256SUMS` file, and publish it (not as a draft). A build without `FILEWIRL_RELEASE` reports the crate version.
