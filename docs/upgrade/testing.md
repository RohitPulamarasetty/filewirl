# Automated testing

Run on 2026-12-17, macOS arm64, on the merged branch.

| Check | Result |
|---|---|
| `cargo test --workspace` | 475 passed, 0 failed |
| `cargo clippy --workspace --all-targets -D warnings` | clean |
| Studio host `cargo test` | 109 passed, 2 ignored |
| `svelte-check` and `npm run build` | 0 errors, 0 warnings |
| Six website checks | passed |
| `check-new-tools.mjs` | passed |
| `cargo deny check`, `make-sbom.py --check` | passed, 783 components |

Run by the workstreams on their own branches and not repeated after the merge: the Studio browser checks
in Chromium and WebKit, the website browser, analytics and Lighthouse checks, and the tool, setting,
damaged-input and limit sweeps in [tool-verification-matrix.md](tool-verification-matrix.md).

New in CI: the two new-screen browser checks, the UI-to-command contract test, and desktop click-through
jobs for the new screens. None of the CI changes has run yet.
