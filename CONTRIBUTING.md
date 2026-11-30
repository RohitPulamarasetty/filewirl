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

The website is buildless: `python3 -m http.server 4173 --directory website`.

Preserve inputs, validate real outputs and test collision/cancellation paths. Claims about native integration, accessibility and performance need separate runtime evidence. Add only operations the installed engine can actually execute. See the [implemented architecture](docs/architecture.md).

Keep pull requests focused and review staged files for credentials, local paths and temporary artifacts. Include dependency licenses and required notices with dependency changes. Original software contributions are Apache-2.0; [branding](assets/BRANDING.md) has separate terms.
