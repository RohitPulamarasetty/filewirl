# Development status

## Current phase
Phase 2 — competitor source research, in progress. Phase 1 complete and published. Phases 3–6 have not started. No production application or website code exists yet.

## Verified foundation
- Exact workspace contained only official logo and `.DS_Store`; no cleanup or old-history backup needed.
- GitHub repository ID 1478202785, created 2026-11-30T17:30:35Z, public, empty refs verified before initialization.
- Owner and active CLI/connector identity: RohitPulamarasetty; admin/push permissions verified.
- Public authenticated profile confirms rohitpulamarasetty@gmail.com. Private email verification endpoint unavailable with current token scope; no scope change requested. GitHub's bootstrap commit response associates both author and committer with RohitPulamarasetty.
- Local author/committer configured from confirmed profile. Global configuration untouched.
- Apache-2.0 selected for original software: permissive distribution and express contributor patent grant; dependency compatibility remains a release gate.
- Official logo preserved byte-for-byte. No application stack selected.

## Research completed so far

- All 15 requested repositories verified accessible, cloned externally and pinned by commit; two additional native references found (Clementine and Convrt).
- Targeted source pass indexed 62 real paths across 17 repositories. Essential findings and limitations are in `RESEARCH.md`; this is not an exhaustive source audit.
- Reviewed native drag/overlay approaches, platform fallbacks, selected registries, queues, output handling, target-size search, archive limits, engine downloads, license texts and release configuration.
- Sampled open issues and upstream release asset sizes. Download sizes are not comparable core measurements.
- No competitor code copied into Filewirl. No processing library, external font, model or engine bundled.
- Desktop architecture undecided. Apache-2.0 applies to original software; every future dependency remains subject to its own audit.

## Actual validation

- Workspace and empty remote refs inspected before initialization; bootstrap has no parent history.
- Logo SHA-256 preserved against the pre-initialization record.
- Competitor Swivel: `swift build --product swivel` passed.
- Competitor Swivel: `swift test --filter JobRunnerTests` failed to compile because local Command Line Tools lack XCTest; zero tests executed.
- Independent Swivel CLI checks passed: two Unicode-name PNG→JPEG conversions with collisions, independently decoded JPEG format/dimensions, unchanged original SHA-256 and existing output, corrupt-input rejection with no output.
- These are competitor CLI checks, not Filewirl application tests or native UI verification.

## Branches and commits

- `main`: `ab2d010` — `chore: initialize filewirl`, pushed and associated with the creator's account.
- Active branch: `docs/competitor-research`, research milestone. Substantial work goes through a focused pull request; do not merge unfinished research as a final architecture decision.

## Local research location

`/Users/rohitkumarpulamarasetty/Documents/filewirl-research`

Contains `inventory.json`, `reviewed-source-index.json`, per-repository metadata and sampled health records, `swivel-build.log`, `swivel-jobrunner-test.log`, `swivel-cli-results.json`, generated fixtures, pinned source checkouts and preserved copies of the two original user briefs. Keep all of this outside Git.

## Known limitations

- Full Xcode is not installed in `/Applications`; selected toolchain is `/Library/Developer/CommandLineTools`. XCTest execution needs a suitable test toolchain. No OS configuration or developer-directory changes made.
- Cargo is not currently on PATH. Framework selection must not be driven by this incidental setup state.
- No Windows or Linux native runtime environment has been verified for this project.
- No native competitor wheel, permission flow, multi-monitor behavior, accessibility behavior, code signing or notarization was verified locally.
- No Filewirl package, installed-size, memory, CPU or latency measurements exist.

## Exact next steps

1. Read the preserved user briefs, `RESEARCH.md` and pinned source index; continue from existing clones without repeating discovery.
2. Finish important processing/security code-path reviews and issue investigation: engine authenticity and update rollback, subprocess cancellation/resource limits, image colour/metadata/animation semantics, PDF fidelity and archive safety.
3. Evaluate native competitor interactions where feasible and record unavailable environments. Resolve the test toolchain without installing large software or changing global settings silently.
4. Establish phase 2 completion evidence. Then write one complete phase 3 product/architecture specification covering every requested feature family, exact format edges, engines, native capability matrix, interaction design, testing, security and release plan.
5. After architecture planning: website design research and implementation, faithful branding derivatives and browser-based visual QA. Then desktop design/native spikes, then production vertical slices.

No release, installer, external deployment or fabricated demonstration has been published.
