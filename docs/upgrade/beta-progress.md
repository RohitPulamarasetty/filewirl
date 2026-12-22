# 1.0.0-beta.1: progress against the completion brief

Branch `app/product-overhaul`. Nothing is pushed, merged, deployed, tagged or published.
Per-tool results are in [beta-inventory.md](beta-inventory.md).

## Done

| Area | What changed | How it was checked |
| --- | --- | --- |
| Routing | Home picks and drops open the compatible-tool chooser | `check-home.mjs` |
| Tools | Empty CSV input refused; merge page count; repeat runs, locked folders, awkward names and empty input added to the sweep | `sweep-all-tools.py --edges` |
| App design | A colour identity per tool family across sidebar, headers and action bars | `capture-ui-audit.mjs` |
| Support | About card, occasional note, `.github/FUNDING.yml`; both links answer, Sponsors listing is public | `check-support.mjs`, GitHub API |
| Website | A page for each of the 87 tools; full-bleed site icons | `claims-check`, `check-seo`, `seo-validate`, `npm test` |
| Linux | Core, CLI and Studio backend tests: 501 pass on ARM64 Debian in Docker, run as an ordinary user (not a desktop session) | `cargo test` |
| Dependencies | No known advisories or licence problems | `cargo audit`, `cargo deny`, `npm audit` |

## Open

- The pages were restyled, not recomposed. No new editors (documents, slides and spreadsheets keep their current previews).
- Real-window macOS checks: Finder drag and drop, native chooser, Wirl "More tools", notifications, playback.
- Windows: needs a Windows runner, which means pushing the branch.
- Linux desktop (window, file manager drag and drop, packages, real-file tool sweep, x86-64): needs a runner or desktop VM.
- The Sponsor button appears on GitHub once `FUNDING.yml` is on `main`.
- Live website: not deployed.
