# Website audit for v1.0 (2026-12-14)

Scope: the static site in `website/` (38 pages plus a new 404 page) at the head of branch `claude/v1-website-83a556`. Everything ran against a **production build served locally** (`website/scripts/site-server.mjs`: the `vercel.json` headers including the CSP, clean URLs, Brotli, `404.html` with status 404). Nothing was deployed, nothing was bought, and no personal data was sent anywhere. Release v0.7.0 was only read (`gh release view`).

This page says what ran, where, and what it showed. Anything not listed under "Run" was **not** run; see "Not verified" at the end.

## Environment

| Item | Value |
| --- | --- |
| Playwright | 1.65.1 (the repo's pin); browsers installed with `npx playwright install chromium firefox webkit` |
| Chromium | 159.0.8154.6 (Chrome for Testing) |
| Firefox | 159.0 |
| WebKit | 27.2 (Playwright's WebKit build, not Safari) |
| axe-core | 4.14.1 via `@axe-core/playwright` |
| Lighthouse | 13.8.0 (`npx lighthouse@13.8.0`), Chromium above, default simulated throttling, mobile and `--preset=desktop` |
| Node | 26.5.0, macOS (Apple silicon) |

Environment limits met on the way: Firefox and Lighthouse's Chrome refused to start inside the agent's sandbox, so both ran from a normal terminal tab (same machine, same commands). Playwright's WebKit on macOS skips links with plain Tab (Safari's default), so the audit presses Option+Tab there; Chromium and Firefox use Tab.

## What changed

| # | Finding | Fix | Commit |
| --- | --- | --- | --- |
| 1 | Unknown paths returned the host's plain 404 | `website/404.html`, copied by `prepare-site.mjs`; root-relative assets and data fetches so it works at any depth; `noindex`, no canonical; not in the sitemap | `a0bf0d5`, `47c8d6f` |
| 2 | Download size shown as "58.8 MB" for a 61,643,264-byte DMG (the code divided by 1024², the label said MB) | Decimal MB everywhere (61.6 MB); exact byte count in the size's tooltip; v0.7.0 size table (bytes, MB, MiB) in `docs/installation.md` | `458d1bb` |
| 3 | Choosing "No thanks" after "Accept" left `_ga`/`_ga_<ID>` cookies and kept the page's tag live | `analytics.js` withdraws: sets Google's `ga-disable-<ID>`, sends consent `denied`, deletes `_ga`, `_ga_*`, `_gid`, `_gat*` for the host and every parent domain, repeats once after 500 ms, applies to other open tabs (storage event), and cleans stale cookies on load when the choice is "denied" or Do Not Track / GPC is on. Re-opening the footer choice no longer silently erases the earlier choice. Privacy page now lists the events, the Google cookies and their lifetime, the `filewirl-analytics` local-storage entry and how to withdraw, including that events Google already received cannot be deleted by the site | `9b3eea2` |
| 4 | Release data of the wrong shape (`{}`, `null`, `platforms` not a list) threw `Cannot read properties of undefined` on `/download` | `site.js` accepts only a non-empty list of platforms that have artifact lists; otherwise the page shows its "could not be loaded" message | `47c8d6f` |
| 5 | `site.js` fetched `downloads.json` and `github-stats.json` relative to the page, which fails on the 404 page at `/a/b/c` | Root-relative | `47c8d6f` |
| 6 | Tool-card headings were cut off with an ellipsis and descriptions truncated after two lines at 320-390 px | Cards wrap their text | `47c8d6f` |
| 7 | axe `label-content-name-mismatch` (serious) on the home page demo: the sample file button and the "Make PDF" wheel action had accessible names that did not start with their visible text | Sample button is named by its visible text with the instruction in `aria-describedby`; wheel label starts with "Make PDF" | `e2f9f09`, `0c5a3dc` |
| 8 | Layout shift of up to 0.06 on `/features` and `/` when Mona Sans replaced the fallback font on a slow connection (CLS 0.057 in Lighthouse mobile for `/features`, the only score below 100 before this fix) | `font-display: optional` plus a `<link rel="preload">` for the font on every page. Trade-off: on a first visit where the font does not arrive within the browser's short block period, that page view keeps the fallback font (Arial with matched metrics); the font is used from the next view. Tuning the fallback's metrics instead reduced nothing in the measurements | `e432f39` |

Also added: `website/scripts/{site-server,website-audit,axe-audit,lighthouse-audit,failure-check,seo-validate}.mjs`, extended `analytics-check.mjs`; `npm test` now also runs `failure-check.mjs`; CI runs `seo-validate.mjs`. `browser-check.mjs` waited for the old aria-label of the sample button; it now waits for the visible size.

## Run

### 1. Cross-browser layout, links, focus, reduced motion (`node website/scripts/website-audit.mjs`)

Per browser: 39 pages (38 + the 404 page, requested as an unknown path) x 8 widths (320, 360, 390, 768, 1024, 1280, 1440, 1920) = 312 loads, each after scrolling the page to trigger scroll reveals.

| Check | Chromium | Firefox | WebKit |
| --- | --- | --- | --- |
| Loads / HTTP status (200; 404 for the unknown path) | 312, pass | 312, pass | 312, pass |
| Horizontal overflow of `html`/`body` | none | none | none |
| Text clipped by an overflow-hiding box, or outside the viewport (outside deliberate scrollers) | none | none | none |
| Text overlapping other text (painted, clipped to scrollers) | none | none | none |
| Console errors/warnings, page errors, failed or 4xx/5xx requests, CSP violations | none | none | none |
| Images without `alt`, broken images, `lang`, exactly one `h1` | none | none | none |
| Tab order and focus ring, at 320 and 1280 px (skip link first, no backwards jumps, no focus on hidden elements, visible indicator) | 2,520 stops, pass | 2,522 stops, pass | 2,520 stops, pass |
| `prefers-reduced-motion: reduce` at 390 and 1280 px: no running animation longer than 50 ms, no smooth scrolling, nothing left faded | 78 loads, pass | 78 loads, pass | 78 loads, pass |

Run once, against the served build: all 82 internal link targets answer 200 and every `#fragment` exists on its page (the `/download#macos|windows|linux` links are state tokens read by `download.js`, not element ids, and are accepted as such); 15 external links are well-formed (14 https, 1 `mailto:`).

External links, HEAD requests only (`AUDIT_EXTERNAL=1`, one run): 13 of 14 answered 200 (GitHub repository, issues, releases, licence, notices, branding, the v0.7.0 DMG, Wikimedia, X, Linktree, GitHub profile, Instagram, Google privacy policy). **LinkedIn answered 405 to HEAD**; sites like it block automated requests, so that link is syntactically valid but not confirmed.

How much to trust a clean result: with `AUDIT_SELFTEST=1` the script injects overlapping text, a clipped box, a 2000 px wide element, an image without alt, a console error, a dead link, a dead anchor and two controls with no focus ring, and reports every one of them. The first complete runs reported about 100 findings per browser; the real ones are fixed above (#6), the rest were measurement artefacts that were corrected in the probe (smooth scrolling caught mid-flight, closed `<details>` content, the off-screen skip link, scrollers, decorative marquee, visually hidden text), then all three browsers were re-run from scratch to 0 findings. One earlier Firefox run (before the final changes) reported one "focused summary not scrolled into view" on the home page at 1280 px; it did not recur in the three later Firefox runs and was not investigated further.

The format marquee on the home page is excluded from the clipping check because it is a decorative scrolling strip; with reduced motion it becomes a wrapping list, and the reduced-motion pass above covers that.

### 2. axe-core (`node website/scripts/axe-audit.mjs`, Chromium)

156 scans: 39 pages x light/dark x 390/1280 px, tags WCAG 2.0/2.1/2.2 A and AA plus best-practice. **0 violations.** axe cannot decide colour contrast for text that floats over gradients, images or the translucent header (475 nodes). Those were re-tested with the decoration removed, and the remaining undecidable texts (the fixed header, the gradient headline, labels in the Wirl demo) were measured directly against their actual background colours with the script's own calculation: all at least 4.5:1 (the lowest measured stop of the gradient headline is 6.7:1; header text 16.9-17.8:1). This is the script's measurement, not axe's.

### 3. Lighthouse (`node website/scripts/lighthouse-audit.mjs`)

78 runs: 39 pages x mobile and desktop, served with Brotli, simulated throttling.

- **All 38 real pages, both modes: Performance 100, Accessibility 100, Best Practices 100, SEO 100.** Worst mobile LCP 1.1 s, worst CLS 0.004, TBT 0 ms.
- **404 page** (Lighthouse needs `--ignore-status-code` to open it): Performance 100, Accessibility 100, **Best Practices 96, SEO 58**, both modes. These cannot reach 100 and should not: SEO loses "page has successful HTTP status code" (it is a 404 by design) and "page is not blocked from indexing" (it is `noindex` on purpose); Best Practices loses "no browser errors in the console" because browsers log "Failed to load resource: 404" for the document itself.
- Informational audits that stay open and do not affect any score: unminified CSS (the site ships readable CSS; compression is applied by the host), unused CSS, back/forward cache, cache lifetime insight, image delivery, network dependency tree and render-blocking (the single stylesheet). 
- Scores come from a local server, not the CDN, with Lighthouse's simulation; live numbers can differ and were not measured.

### 4. Analytics consent (`node website/scripts/analytics-check.mjs`, Chromium)

Google is never contacted. Its hosts are intercepted in the browser and `gtag.js` is replaced by a stand-in that does what Google documents: sets `_ga` and `_ga_<ID>` on `config`, sends a hit per event, and sends nothing while `window["ga-disable-<ID>"]` is true. Asserted: no request, storage or cookie before a choice; No thanks and Do Not Track stay silent (DNT beats a stored "granted"); Accept loads the tag under the real CSP with no violations; **withdrawing through the footer deletes `_ga` and `_ga_<ID>` and leaves an unrelated cookie, stops later events (hit count stays at 1), disables the tag in a second open tab through the storage event, and stays silent on later page loads; granting again works; stale `_ga` cookies are removed on load when the choice is denied or DNT is on; a `_ga` set on a parent domain (`www.filewirl.test` to `filewirl.test`, Chromium host mapping) is deleted too.** The new assertions fail against the previous `analytics.js`. Not verified: what Google's real `gtag.js` does when `ga-disable-<ID>` is set or cookies disappear (documented Google behaviour, not exercised, because that would mean sending hits to Google).

### 5. Failure scenarios (`node website/scripts/failure-check.mjs`, Chromium, 35 checks)

**There are no serverless functions**: no `api/` directory at the repository root or in `website/`, and no `functions` or `crons` in `vercel.json` (the script fails if one appears). The site's runtime surface is two same-origin JSON files and the 404 route, and these are what was tested:

- `downloads.json` on `/download`: connection refused, HTTP 500, 404, 429 with `Retry-After`, malformed JSON, HTML instead of JSON, empty body, `null`, `{}`, `platforms` not an array, no platforms, and a response that never arrives: no uncaught error, no overflow, a "could not be loaded" message, no download offered, a link to GitHub Releases, and the loading state removed by the 8 s safety timer. Seven tampered artifacts (not verified, other host, query string, wrong extension, bad checksum, zero or string size) are never offered.
- `github-stats.json` (counters): refused, 500, malformed, negative, absurd, string and fractional values: nothing wrong is displayed.
- Unknown paths (`/nope`, `/a/b/c/d`, a 3,000-character path, `/api/anything`, `/index.php?id=1`, a traversal attempt, malformed percent-encoding, `/404`): 404 with the branded page, `noindex`, no canonical; `/features/` redirects to `/features`. The 404 page loads its styles and scripts at depth with no failed request.
- Bad input to a server and upstream timeouts do not apply: there is no server code. The download buttons point at GitHub; GitHub rate limiting is not simulated beyond the HTTP 429 case above for the data files.

### 6. SEO, AEO, GEO (`node website/scripts/seo-validate.mjs`, plus the existing checks)

Passed: `check-website.mjs` (38 pages, 1,221 references), `check-site-discovery.mjs`, `check-seo.mjs`, `check-site-domain.mjs`, and `seo-validate.mjs`: per page a title of at most 70 characters and a 70-170 character description, both unique; canonical equal to the page's clean URL; complete Open Graph and Twitter tags with image alt; no stray `noindex`; exactly one JSON-LD block that parses, has `@context` schema.org, **every `@id` reference defined in the same graph**, the required `SoftwareApplication` properties and a version number, absolute https URLs, FAQ questions with answers and visible on the page, HowTo steps, breadcrumb positions in order; `sitemap.xml` lists exactly the 38 pages, no duplicates, no `.html`, not the 404 page; `robots.txt` allows all and names the sitemap; `llms.txt` starts with an H1 and a summary, and every link into the site is a listed page or data file; the 404 page is `noindex`; `og-image.jpg` is 1200x630 as declared. `llms.txt` is kept because it is cheap and harmless; no search engine is documented to rank on it.

Not done: validation with Google's Rich Results Test or the schema.org validator (online tools; the JSON-LD was validated structurally by the script above, not against Google's eligibility rules). No Search Console data.

### 7. Existing suites

`npm test` in `website/` (`browser-check.mjs`: Playwright + axe across 320-2560 px, both themes, every page, interactions, download detection, layout-shift check, plus the two scripts above) and `node --check website/app.js` pass on the final tree.

## Not verified, and remaining items

1. **The 404 status on the real host.** `website/404.html` is a static file in the build output, which Vercel serves with status 404 for unknown paths, but this was only verified on the local server that imitates it. The PR's preview deployment was built but sits behind Vercel Authentication (every path, including `/nope`, answers 302 to the login page without credentials), so it could not be checked unauthenticated. To confirm: open `/nope` on the preview while signed in and check for the branded page and status 404 (`vercel curl /nope` or the browser network panel). Behaviour of the host for malformed percent-encoding was not checked (the local server answers 404).
2. **Real Google Analytics** (see 4). Also not checked: Google's cookie domain choice on `filewirl.app` once that domain is live; the code deletes every parent domain with two or more labels, tested on a mapped test domain only.
3. **Safari, real devices, other Firefox/Chromium versions.** WebKit here is Playwright's build; 320-1920 px widths are emulated viewports, not phones. Touch and screen-reader behaviour were not tested with VoiceOver, NVDA or TalkBack; axe and the keyboard checks are automated only.
4. **Live performance.** Lighthouse ran on a local server; the live site (CDN, HTTP/2) was not re-measured after these changes.
5. **LinkedIn** link unconfirmed (405 to HEAD).
6. **Font trade-off** (#8 above): first-visit page views on slow networks may keep the fallback font.
7. Card descriptions on `/features` now show their full text, so card heights vary between rows on narrow screens; the Playwright check that all cards share one height still passes at its test width.
8. The Windows/Linux/macOS installers and the `install.sh` flow were not exercised here (outside this task).
9. Contrast of text over the demo's own images is measured at the label's background colour, not per pixel.

## Reproduce

```bash
cd website && npm ci && npx playwright install chromium firefox webkit
node scripts/website-audit.mjs                 # BROWSERS=, WIDTHS=, AUDIT_EXTERNAL=1, AUDIT_OUT=, AUDIT_SELFTEST=1
node scripts/axe-audit.mjs
node scripts/lighthouse-audit.mjs [/path ...]  # needs network once for npx lighthouse@13.8.0
node scripts/failure-check.mjs
node scripts/seo-validate.mjs
npm test
```
