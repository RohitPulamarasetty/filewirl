# Development

How to build, run and test Filewirl. [Architecture](architecture.md) explains where things live.

## You need

- The Rust toolchain from `rust-toolchain.toml` (rustup picks it up by itself)
- Node.js 22.12 or newer for Studio and the website
- [NASM](https://www.nasm.us/) on x86 computers, for the AVIF decoder
- macOS: the Command Line Tools (`xcode-select --install`)
- Windows and Linux: the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

## Engine and command line

```sh
cargo build --release -p filewirl-cli
cargo test --workspace --locked
```

MP3, Opus and video tools need the media engine next to the binary. Build it with `scripts/build-media-engine.sh`; debug builds also accept `FILEWIRL_MEDIA_ENGINE=/path/to/filewirl-media`.

## Studio

```sh
cd apps/studio
npm ci
npm run check
npm run build
```

`npm run dev` serves the interface in a browser, where the native calls are missing. To run the real app on Windows or Linux, use the Tauri CLI from `apps/studio`. `.github/workflows/desktop-packages.yml` has the exact packaging steps.

After adding or changing a tool in the engine, regenerate the registry that Studio reads:

```sh
python3 scripts/sync-tool-registry.py target/debug/filewirl
```

## macOS app

Use a new folder outside the checkout:

```sh
scripts/build-desktop-macos.sh ../filewirl-build
open ../filewirl-build/Filewirl.app
```

This builds the menu bar app with Studio inside it. `scripts/build-macos.sh` builds the menu bar app alone and `scripts/build-studio-macos.sh` builds Studio alone. The result is signed ad hoc, so it runs on your computer but is not meant to be shared.

`python3 scripts/install-macos.py ../filewirl-build/Filewirl.app` puts a build in your Applications folder. It checks the new copy before replacing the old one.

For a universal disk image:

```sh
FILEWIRL_STUDIO_WEB=../filewirl-build/studio/web scripts/build-universal-macos.sh ../filewirl-build/Filewirl.app ../filewirl-universal
python3 scripts/package-macos.py ../filewirl-universal/Filewirl.app ../Filewirl.dmg --development
```

`FILEWIRL_RELEASE` sets the version the app reports, for example `1.0.0-rc.1`.

## Website

The site is plain HTML, CSS and JavaScript:

```sh
python3 -m http.server 4173 --directory website
```

[website/README.md](../website/README.md) explains which pages are generated.

## Tests

Before a pull request:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

Then whatever covers your change:

| Changed | Run |
| --- | --- |
| macOS app | `scripts/test-macos.sh` |
| Studio host | `cargo test --locked` in `apps/studio/src-tauri` |
| Studio interface | `npm run check` and `npm run build` in `apps/studio`, then `scripts/run-ui-checks.sh LOGS` |
| Engine output | `sweep-all-tools.py`, `test-settings-matrix.py` and `test-tool-limits.py` in `scripts`, each with `--engine PATH` |
| Release scripts | `python3 scripts/test-release-scripts.py` |
| Website or documents | `node scripts/check-website.mjs` and `node scripts/check-release-claims.mjs` |

The browser checks need Playwright once: `npm ci --prefix website --ignore-scripts`, then `npx playwright install` in `website`. They replace the native side with doubles, so they cover the interface and not the files.

To test the real window on a Mac, `scripts/test-studio-real.py` drives every tool through the interface and reads the results with other software. `scripts/test-studio-flows.py` covers cancelling, notices, folders, undo and restarts. Both need a build with the test driver in it; the scripts explain how.

`scripts/check-reset.mjs` presses Reset with the mouse in every tool, before and after a run, a failure and a cancelled job, and compares the settings and the request sent to the engine with those the tool opened with.

`scripts/docker-verify.sh` runs the engine suites inside Linux containers.

## Other scripts

| Script | Use |
| --- | --- |
| `capture-ui-audit.mjs OUT` | Pictures of every Studio page at several sizes and scales, and a list of layout problems |
| `measure-performance.py` | Start time, memory and conversion speed against fixed budgets |
| `check-image-pdf.py` | Opens image PDFs with macOS PDFKit as a second opinion |
| `refresh-desktop-macos.sh` | Builds the Mac app, tests it and installs it for you |
| `make-installer-art.py` | Redraws the Windows installer pictures and Linux icons from the logo |
| `capture-website-shots.mjs` | Retakes the screenshots on the website and in the README |
