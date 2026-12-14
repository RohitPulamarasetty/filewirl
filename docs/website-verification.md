# Website verification (2026-12-14)

Audit of the static site in `website/` at the commit this branch started from (v0.7.0 data), against the live site `https://filewirl.vercel.app` (read-only GET requests only) and a local build served with the headers from `website/vercel.json`. Nothing was deployed, no DNS or hosting settings were touched, and `filewirl.app` was not contacted (it is not live).

Tooling: Node 26.5, Playwright 1.65.1 + axe-core 4.14.1 (the repo's pinned versions) and Lighthouse 13.8.0 with Google Chrome, installed in a temporary directory outside the repository. The site is plain HTML/CSS/JS built by `website/scripts/prepare-site.mjs` (not Astro).

## 1. Existing checks

| Command | Result |
| --- | --- |
| `node --check website/app.js` | pass |
| `node scripts/check-website.mjs` | pass: 38 pages, 1221 asset/navigation references, 98 unique tools |
| `node scripts/check-site-discovery.mjs` | pass |
| `node scripts/check-seo.mjs` | pass: 38 pages, 128 images with alt text and matching dimensions |
| `node scripts/check-site-domain.mjs` | pass for `https://filewirl.vercel.app` and `https://filewirl.app` builds |
| `npm test` in `website/` (Playwright + axe, 320-2560 px, both themes, all pages) | pass, before and after the fixes below |
| `node scripts/check-search.mjs` | not a website check (app search speed). One run failed: "search over 5072 tools took 107.8 ms at p95" while the machine was running other work; not re-investigated here. Treat as a timing flake until it fails on an idle machine. |

## 2. Crawl (Playwright, Chromium)

A crawler followed every sitemap URL plus every internal link found in the rendered DOM, recording status, console messages, CSP violation events, failed requests, canonical, description, Open Graph and Twitter tags, JSON-LD parse results, image load state and alt attributes, heading count, `lang`, viewport, anchors, and horizontal overflow at 1280 px. It also fetched every internal asset link and every URL in `llms.txt`.

Results, identical for the local build and the live site (live pages were byte-identical to the local build for `/`, `/download`, `/privacy`, `/features`, `/about`, `/merge-pdf`, and for `sitemap.xml`, `robots.txt`, `llms.txt`, `downloads.json`, `install.sh`, `github-stats.json`, `styles.css`, `site.js`, `analytics.js`):

- 38 pages crawled, all HTTP 200; sitemap lists exactly the same 38 paths; no page is noindex; `llms.txt` has 41 distinct links, all of which resolve (task pages all present).
- Every page has title, description, canonical (path matches the page), complete Open Graph and Twitter card, `lang`, viewport, exactly one `h1`, parseable JSON-LD, no broken images, no horizontal overflow, no CSP violations, no failed requests, no `.html` links.
- Legacy `/download.html` returns 308 to `/download`. Unknown paths return Vercel's default plain 404 (`NOT_FOUND`), not a branded page (not changed).
- External links found (not requested): GitHub repository, issues, releases, LICENSE, notices and branding, the v0.7.0 DMG, Wikimedia (image credit), X, Linktree, LinkedIn, Instagram, Google privacy policy.
- False positives of my crawler, checked by hand and not defects: `/download#macos` is a state token written by `download.js` (it selects the platform and is not an element id); one hidden `<img id="output-thumbnail">` without `src` belongs to the Wirl demo.

**Defect found (live and local): console warning on all 38 pages** - `Error with Permissions-Policy header: Unrecognized feature: 'interest-cohort'`. The FLoC directive is obsolete. Fixed by removing it from the `Permissions-Policy` header in `website/vercel.json` (camera, microphone, geolocation stay denied). Re-crawl: zero console messages.

## 3. Lighthouse (13.8.0, default simulated throttling: mobile = slow 4G phone, desktop preset)

Live site, before fixes:

| Page | Mode | Perf | A11y | Best practices | SEO | LCP | CLS | TBT |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Home | mobile / desktop | 98 / 100 | 100 / 100 | 100 / 100 | 100 / 100 | 1.5 s / 0.5 s | 0 / 0.01 | 130 / 80 ms |
| Download | mobile / desktop | 94 / 100 | 100 / 100 | 100 / 100 | 100 / 100 | 1.1 s / 0.4 s | 0 / 0.013 | 280 / 10 ms |
| compress-pdf (task page) | mobile / desktop | 100 / 100 | 100 / 100 | 100 / 100 | 100 / 100 | 1.4 s / 0.4 s | 0 / 0 | 20 / 20 ms |
| Privacy | mobile / desktop | 100 / 100 | 100 / 100 | 100 / 100 | 100 / 100 | 1.3 s / 0.4 s | 0 / 0 | 40 / 10 ms |

Scores moved between runs on the same page: three more live runs of the download page on mobile scored 80, 78 and (earlier) 94 with CLS 0.58 in one of them. That led to the next defect.

**Defect: layout shift on the download page.** `/download` builds its platform picker and detail card from `downloads.json` after first paint. With a slow response, the empty picker (0 px) and a one-line "Loading release information" card grew to 77-248 px and 760-1630 px, pushing the rest of the page down. Reproduced by delaying `downloads.json` by 700 ms: CLS 0.57 at 360 px, 0.53 at 768, 0.33 at 1024, 0.20 at 1280. Lighthouse on the original build served locally: Performance 78, CLS 0.584.

Fix (`website/styles.css`, `download.html`, `download.js`): reserve the loaded size (`.platform-options` min-height 77 / 246 px; `.download-detail` min-height 760 / 850 / 900 px by breakpoint, measured from the real loaded heights of the macOS card), keep the heading and "Loading" line visible (so the first paint and LCP are unchanged), hide only the empty parts below them until the data arrives (`data-loading`, removed on success, on failure, and after 8 s as a safety net), hide the empty card without JavaScript, and preload `downloads.json`. A first attempt that also hid the heading and lede dropped CLS to 0 but pushed LCP from 1.4 s to 3.6 s, so it was rejected.

After: delayed-JSON CLS 0.008 / 0.015 / 0.022 / 0.016 / 0.013 at 360 / 390 / 768 / 1024 / 1280 px. Local Lighthouse download page on mobile: Performance 78 -> 100, CLS 0.584 -> 0.004, LCP 1.4 s -> 1.4 s. A Playwright regression check was added to `website/scripts/browser-check.mjs` (CLS under 0.05 at 360, 768, 1280 with `downloads.json` delayed 800 ms).

Local build after fixes (served without compression or HTTP/2, so only Lighthouse's simulated numbers are comparable): all four pages, both modes, scored 100 for Performance, Accessibility, Best Practices and SEO. Mobile LCP 1.4-1.5 s, CLS at most 0.013, TBT at most 30 ms. The post-fix build was not deployed, so the live numbers above remain the "before" figures.

Not fixed: Lighthouse reports a small "forced reflow" (`scrollY` read in `updateHeader`, `site.js`) and a network dependency chain (HTML -> JS -> `downloads.json`) as informational insights; neither changes a score.

## 4. Layout screenshots

Every one of the 38 pages was loaded at 360, 768 and 1280 px in light and dark (228 loads). Automated checks per load: `scrollWidth` versus viewport, any visible element whose box leaves the viewport without a scrolling ancestor, clipped text, and that `data-theme` matches the requested scheme. Result: 0 issues. Full-page screenshots of the home, download, features, privacy, about and one task page were saved for each width and theme and I looked at 360 dark `/download` and 768 light `/` (no clipping or overflow). Full-page captures show the below-the-fold home sections faded because scroll reveals fire on scroll; after scrolling through the page every section heading has opacity 1. Screenshots are in a temporary directory and are not committed. I did not visually inspect every screenshot; the other pages were covered by the automated checks and the repo's own axe/overflow test across 320-2560 px.

## 5. Claims versus the app and the release

- **Release v0.7.0** (`gh release view`): published 2026-12-13, marked pre-release, not draft. Every artifact in `website/downloads.json` (DMG, Windows setup.exe, AppImage, DEB, RPM) matches the release asset name, byte size, GitHub digest and `SHA256SUMS.txt` line (5 of 5), URLs point at `/v0.7.0/`, and all are marked verified, development and (macOS) not notarized, which the page states ("developer preview", "isn't notarized"). The `.app.tar.gz`, `latest.json` and source tarball are correctly not offered as installers.
- **`install.sh`**: embeds the same four SHA-256 values and file names; its own SHA-256 (`43c51cdf...`) equals the value in the install commands on the download page, `README.md` and `docs/installation.md` (macOS, Windows and Linux commands all appear verbatim in the docs).
- **Counters**: "2 stars" equals the GitHub API count; "161 downloads" equals the sum of download counts over installer files (DMG, EXE, AppImage, DEB, RPM) of all releases, as `scripts/make-website-stats.py` defines it. (Summing every asset gives 184, which is not what the site claims.)
- **Requirements**: "macOS 13 Ventura or later" matches `LSMinimumSystemVersion` 13.0 in `apps/macos/Info.plist` and the Studio build script. Windows 11 / Linux requirement text was compared to the docs only, not tested on those systems.
- **Tool list**: `apps/studio/src/toolRegistry.json` has 72 tools; `check-site-discovery.mjs` asserts each registry title appears on `/features`, and it passes. The features page lists 98 entries (a wider catalogue including workflows and sub-operations) with per-category counts of 22, 15, 11, 7, 16, 6, 14 and 7. The site never states a total tool count, so there is no 72-versus-98 contradiction to fix; if a total is ever stated it must say which catalogue it counts.
- **Stale documentation fixed**: `docs/website.md` still said Windows and Linux installers are not published; it now says they are listed from the v0.7.0 release.
- **Size label**: the page shows "58.8 MB" for the DMG (61,643,264 bytes) because `site.js` divides by 1024 x 1024. macOS Finder would show 61.6 MB. Not changed (a unit-label choice for the owner).
- **Not tested**: the installers themselves were not downloaded or run, the Windows and Linux installation instructions were not executed, and format lists on task pages were not re-verified against the engine in this pass (they are covered by earlier audits and `check-seo` copied-text checks).

## 6. Analytics and consent

The task description assumed an existing test that GA4 loads only after Accept. There was none: `check-site-domain.mjs` proves the tag is present or absent per build, not what happens in a browser. Added `website/scripts/analytics-check.mjs` (run by `npm test` in CI). It builds the site with and without `GA_MEASUREMENT_ID=G-TEST123456`, serves it with the real headers including the CSP, intercepts the Google hosts inside the browser (Google is never contacted), and asserts:

- Default build contains no analytics script and no banner.
- Analytics build, first visit: banner shown; no request to Google, no `gtag`, no localStorage entry, no cookie; navigating on without choosing still sends nothing.
- "No thanks": banner closes, `denied` stored, reload shows no banner, zero Google requests.
- "Accept analytics": `gtag/js?id=G-TEST123456` requested, `granted` stored, zero CSP violations and no console errors; the next page loads the tag without asking; the footer "Analytics choice" button asks again.
- Do Not Track: no banner, no footer button, no request; it also overrides a stored `granted`.

All pass. **Privacy page accuracy**: its statements (banner first; nothing loaded or stored before Accept; ignoring the banner means no script; three event types; Google cookies and IP handling disclosed; hosting logs; downloads from GitHub; app contacts only the update host) agree with `analytics.js` and the test above. Limits: declining after accepting stops the tag only on the next page load and does not delete cookies Google already set; this is not stated on the privacy page. The statements about the desktop app (no telemetry, update checks only) were not re-verified here. The production site currently has no `GA_MEASUREMENT_ID`, so live pages carry no analytics tag (confirmed: the live home page contains no `analytics.js` or measurement-ID tag).

## 7. Summary of changes

| Defect | Fix | Coverage |
| --- | --- | --- |
| Console warning on every page (`interest-cohort`) | removed from `Permissions-Policy` in `website/vercel.json` | crawl re-run; takes effect on live only after the next deploy |
| Download page layout shift up to 0.58 | reserved sizes, hidden empty parts, preload | `browser-check.mjs` CLS assertion |
| No consent test | `analytics-check.mjs` | `npm test` |
| Stale "installers not published" text | `docs/website.md` | none needed |

## 8. What was not done

No deployment, so none of the fixes are on the live site yet. No Lighthouse run of the live site after the fixes. No real-device or Safari/Firefox testing (Chromium only). No broken-link check of external URLs. No test of `filewirl.app` (not live; covered only by the build-time `check-site-domain.mjs`).
