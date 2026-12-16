# Engineering audit (upgrade pass, 16 December 2026)

Scope: `crates/core`, `crates/cli`, `apps/studio` (frontend read only),
`scripts/`, workflows. Base `main` at `8afaca7`. Security items are in
[security-privacy-audit.md](security-privacy-audit.md). This was a targeted
read of about 86,000 lines, not a line-by-line review. `apps/macos` was not
audited.

| ID | Severity | Finding | Status |
| --- | --- | --- | --- |
| U-E1 | Medium | GNU sparse files in a TAR were dropped as "links, devices or unsafe paths" | fixed |
| U-E2 | Low | Notification preferences were written in place, unlike the other settings | fixed |
| U-E3 | Low | Studio's animation and palette commands leave `inner.active` set if their blocking task panics before clearing it | open |
| U-E4 | Info | `ravif` is a direct dependency with no direct use | kept |

**U-E1.** `extract_tar`, repacking, browsing, listing and testing accepted only
`is_file()` (and, for extraction, `Continuous`). `tar --sparse` stores files
with holes as `GNUSparse`, which the reader can expand. Test:
`gnu_sparse_files_are_extracted_not_skipped`. PAX-format sparse files were not
tested.

**U-E2.** `apps/studio/src-tauri/src/notify.rs` now writes aside and renames.
Covered by the existing `preferences_persist`; a crash mid-write was not
simulated.

**U-E3.** `preview_animation` and `choose_animation` clear the flag inside the
closure (`workspace.rs`). A panic there would make later jobs report "Another
operation is active" until Studio restarts. No input that panics was found, so
nothing was changed. A drop guard would close it.

**U-E4.** `ravif` in `crates/core/Cargo.toml` turns on the `asm` and
`threading` features of the encoder that `image` uses. Removing it would change
AVIF speed.

## Frontend and website

Read only, no edits. No command name or argument mismatch between
`apps/studio/src` and the Rust commands, and `{@html}` is used only with the
bundled Wirl glyphs. Nothing to hand over.

## Verification

`cargo test --workspace` (engine and CLI) and `cargo test` in
`apps/studio/src-tauri`, on macOS arm64. Windows and Linux were not run.
