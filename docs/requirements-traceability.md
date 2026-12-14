# Requirements traceability

Maps the owner's standing requirements (the briefs of 13 and 14 December 2026) to where each is implemented and what evidence supports it. "Evidence" names a file, test or run; "Gap" says what is not shown. Status words: **met** (evidence for the stated scope), **partly** (works with named limits), **open** (not done or not possible without outside access).

| # | Requirement | Where | Evidence | Gap | Status |
| --- | --- | --- | --- | --- | --- |
| R1 | Keep every tool; never remove to pass an audit | `apps/studio/src/toolRegistry.json` (72 tools) | `scripts/sync-tool-registry.py` check; tool sweep 72/72 | None known | met |
| R2 | Process offline, never overwrite inputs | engine, `crates/core` | `docs/security-audit.md` S-17; `cargo deny` bans HTTP/TLS crates; fuzz run: 0 modified inputs in 11,100 runs; sweep checks originals | Network capture not performed | met (code and tests) |
| R3 | Every tool, every setting verified | `docs/tool-settings-verification.md`, `docs/tool-verification.md` | 169-row matrix, independent readers | macOS only; shared options struct silently ignores unused options | partly |
| R4 | Valid, invalid, corrupt, empty, large, unusual files | `scripts/fuzz-inputs.py`, `scripts/test-tool-limits.py`, `scripts/sweep-all-tools.py` | 11,100 fuzz runs, 78 limit cases, 61 damaged-input checks | Fuzzing covers 20 seed formats, not media or Office variants | partly |
| R5 | Wirl: unified ring, dynamic segments, direct execution, Studio handoff | `apps/studio/src/Wirl.svelte`, `crates/core/src/wirl.rs`, `apps/macos` | `docs/wirl-execution-matrix.md`; `scripts/check-wirl.mjs` (ring sizes 1-6) | Real file-manager invocation, multi-monitor, Studio running-vs-closed handoff not exercised | partly |
| R6 | Studio UI/UX, themes, accessibility | `apps/studio/src` | `docs/studio-ui-verification.md`: 390 screenshots, 0 layout findings, axe 0 violations on four screens | Packaged app not launched here; contrast checked by axe on four screens | partly |
| R7 | Native integrations | `apps/studio/src-tauri/src/integrate.rs`, `apps/macos` | Unit tests | No real Explorer, Finder, Linux file manager run | open |
| R8 | Test the published v0.7.0 artifacts | `docs/platform-compatibility.md` | Checksums, signatures, 13/13 installed-app checks on macOS | Fresh install by a person, upgrade from 0.6.0, in-app update on a real machine | partly |
| R9 | Media codecs, decode and encode verified separately | `docs/media-compatibility.md` | PyAV-measured results | Windows, Linux, HE-AAC, AC-3, MPEG-2, AV1 | partly |
| R10 | Security: fuzz, archives, update keys, dependencies | `docs/security-audit.md` | S-11 keyring and S-13 free-space limit tested; fuzz; cargo audit/deny in CI | No packet capture; no external pen test | partly |
| R11 | Licensing and notices | `docs/licensing.md`, `THIRD_PARTY_NOTICES.md` | SBOM and notices checks in CI; font reserved-name read | Codec patents, LGPL replaceability on signed installers, trademark: need legal review | open (needs a lawyer) |
| R12 | Website complete and accurate | `docs/website-verification.md` | 38 pages crawled, Lighthouse 94-100, release data matches v0.7.0 | `filewirl.app` not live; GA/GSC IDs not supplied; branded 404 missing | partly |
| R13 | Release automation reliable | `.github/workflows/*` | Sync workflow run again on 14 Dec under the new Actions settings; install-commands jobs | A new release is the only full test | partly |
| R14 | Free signing alternatives, honest status | `docs/signing.md` | Published DMG checked: ad-hoc, rejected by Gatekeeper | Paid credentials unavailable by owner decision | open (by decision) |
| R15 | Clean reproducible local build data | local machine | Build output cleaned on 13 Dec; repository folder now about 5.7 GB | Research checkouts (8.7 GB) kept on purpose | met |
| R16 | No fabricated results | all docs | Each claim names its evidence kind | | met |
