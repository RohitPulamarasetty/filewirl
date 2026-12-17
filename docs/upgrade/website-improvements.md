# Website improvements (2026-12-16)

Branch `worktree-agent-ad52562cee9c59a89`. Nothing was deployed, pushed or submitted anywhere.

## Fixed: claims that did not match the published app

The published release is 0.7.0. The site on `main` described work that came after it and is not in any installer.

| Claim removed | What 0.7.0 does |
| --- | --- |
| HEIC opens and saves on Linux with libheif; a Windows DLL works too | HEIC is macOS only (`system_codec.rs` at tag `v0.7.0`, release notes) |
| "After 0.7.0" Windows codecs and an installed FFmpeg open phone video | Removed; only the Mac handles H.264 and HEVC |
| "All tools 98" (catalogue rows, including workflows and duplicates) | The app registry has 72 tools; the directory now lists exactly those |

This fix matters before anything else here: `main` (and so the live site) still shows the old statements until this branch is merged and deployed.

## Changes

- Directory and home categories are generated from `apps/studio/src/toolRegistry.json` (9 categories, 72 tools).
- New pages: `/docs`, `/faq`, `/changelog` (the two public releases), `/compare`, six dated comparisons and `/offline-file-converters`. Source: `website/pages.json`, `website/scripts/content.mjs`.
- Navigation: Features, Docs, Compare, Changelog, About, GitHub, Download. The external "Releases" header link became the internal Changelog; Releases stays in the footer.
- The menu now folds at 1023 px (it overlapped the wordmark at 900 px with the new links).
- Home: links to documentation, comparisons and changelog. Features: "Ways to work" (Wirl, search, file managers) replaces the workflow rows. Download: requirements and first-launch warnings in plain text, also visible without script.
- Tables turn into labelled blocks on narrow screens instead of scrolling sideways.
- Icons, manifest, Organization data: see [brand-visibility.md](brand-visibility.md). Analytics: [analytics-verification.md](analytics-verification.md).
- The release-sync workflow now regenerates pages after rewriting `downloads.json`.

## Not done

- **Screenshots are from the 0.3.0 app** (`assets/shots/manifest.json`). They are real captures and the page does not claim a version for them, but 0.7.0 captures should replace them. That needs a person, or permission for an agent to drive the installed app.
- No screenshots on the new pages or task pages.
- `docs/website.md` and `CONTRIBUTING.md` still describe the old catalogue source and were outside this task's allowed paths.
- A release now also needs a changelog entry in `website/pages.json`; `claims-check.mjs` fails until it is added, including in the release-sync run.
- Real phones, Safari and screen readers were not used; widths are emulated in Chromium.

## Second pass (2026-12-17): rendered inspection

All 50 built pages were captured at 390, 820 and 1440 px in light and dark (300 full-page shots, Chromium). Contact sheets of a selection were looked at; all shots were checked by script for sideways overflow, broken images and console errors (only the expected 404 status on the 404 page).

Fixed:

- `/features` on phones: cards were 232 px tall and mostly empty. They are 144 px, and the column width no longer clips descriptions at 680, 1023, 1024 or 2100 px.
- `/privacy` section headings were as large as page headings.
- Pages now use the words of the mapped searches ([keyword-map.md](keyword-map.md)).
- The Analytics check failed on Linux CI: the download page preselects the visitor's system, so choosing Linux there is no change. The check now starts from `/download#macos`.

External links: 34 checked, all answered 200 except LinkedIn, which answers 999 to scripts.

`scripts/check-release-claims.mjs` (workflow `claims.yml`) fails on tool totals that disagree with the registry and `upcoming-tools.json`, on unreleased features in README or installation steps outside a "not released" section, on a tool that is neither in the published tag nor listed as upcoming, and on release notes without the right status.
