## What and why

## How it was checked
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`
- [ ] Inputs are preserved and outputs are validated without overwriting existing files
- [ ] Docs, `docs/capability-matrix.md` and `CHANGELOG.md` updated for user-visible changes
- [ ] Staged files contain no private notes, local paths, credentials or temporary artifacts
