# Website improvements (2026-12-16)

The product-wide redesign is tracked in [website-redesign-tracker.md](website-redesign-tracker.md). The published website remains tied to v0.7.0 until v1.0.0 release approval.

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

## v1.0.0 candidate follow-up (2026-12-17)

The public site still describes the 72 tools and installers in v0.7.0. The candidate adds 15 tools behind the existing publication gate. Shared page layouts now use smaller top sections, a single accent background, quieter borders, and a consistent reading measure. Comparison tables retain their labelled rows on small screens. The download page explains how to choose a Linux package and verify a checksum. The comparisons and changelog link readers to release-specific requirements and evidence.

| Finding | Cause | Correction and regression evidence |
| --- | --- | --- |
| FW-WEB-01, medium | A rapid Studio screenshot-tab change could leave two panels painted or an old panel mid-transition while the selected tab had moved. | Activate one panel synchronously, fade only the active panel and cancel its animation on the next switch. The browser test exercises rapid changes, Home, End and arrow keys. |
| FW-WEB-02, minor | Tapping outside the mobile navigation left it covering the page. | Close on an outside pointer action. The browser test also exercises Escape and navigation. |
| FW-WEB-03, medium | Corrupt installer metadata could throw on an empty entry or offer a URL for a release different from the version shown. | Skip empty entries and require the installer tag to match its listed version. The failure suite covers both cases and existing download fallbacks. |
| FW-WEB-04, high | The deployed Google tag could report query and campaign values in automatic events despite the URL provided in the configuration. | Keep analytics off until footer opt-in, remove unknown URL parameters and anchors before the tag loads, and skip launches where the incoming referrer contains details that could be exposed. A local run of the real tag intercepted one page view and one download-click request with sanitized addresses. The analytics suite covers consent, withdrawal, cross-tab state and tracking blockers. [Analytics evidence](analytics-verification.md). |
| FW-WEB-05, minor | Four pages lacked enough task guidance in the static content audit. | Added download and checksum guidance, comparison criteria, workflow-specific format checks and changelog links to the matching installer. All 49 pages pass the content and metadata checks. |

Before-and-after captures cover home, features, downloads, docs, a comparison, a task guide and privacy in desktop light and mobile dark. They show the local website build and the existing published product captures. Candidate product captures need the release gate before they can replace those currently shown to visitors. No deployment or GA4 property change was made in this pass.
