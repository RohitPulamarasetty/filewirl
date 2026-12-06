# Contributing

Filewirl welcomes focused fixes, reproducible bug reports and small improvements to verified tools. Discuss broad changes in an issue before adding dependencies or new formats.

Set up, build and test from source with the [development guide](docs/development.md). In short, before opening a pull request:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
node scripts/check-website.mjs
```

Preserve inputs, validate real outputs and test collision/cancellation paths. Claims about native integration, accessibility and performance need separate runtime evidence. Add only operations the installed engine can actually execute. See the [implemented architecture](docs/architecture.md).

Keep pull requests focused and review staged files for credentials, local paths and temporary artifacts. Include dependency licenses and required notices with dependency changes. Original software contributions are Apache-2.0; [branding](assets/BRANDING.md) has separate terms.

The website catalogue and availability live in `website/features.json`; platform artifacts live in `website/downloads.json`. Mark working source routes only after processing verification, and add installer links only after checking the release, version and SHA-256. The website itself stays buildless.

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md). User-visible changes go in the Unreleased section of [CHANGELOG.md](CHANGELOG.md).
