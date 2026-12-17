# Website

Static, buildless site in `website/` (HTML, CSS, vanilla JS), deployed on Vercel.
`vercel.json` runs `node scripts/prepare-site.mjs .output`.

## Sources of truth

- **Page titles and meta descriptions** live in each page's `<head>`. `scripts/prepare-site.mjs` reads them to generate canonical, Open Graph/Twitter tags, JSON-LD (SoftwareApplication, WebSite, WebPage, BreadcrumbList, Person, FAQPage), `sitemap.xml` and `robots.txt`. Preview builds are `noindex`.
- **Release data** is `website/downloads.json` (schema 2). Versions, sizes and installer links are never hardcoded in pages. Only artifacts that are `verified`, have a SHA-256 and live under this repository's GitHub Releases are offered; a system without one is shown as unavailable.
- **Tool catalogue** is `website/features.json`. `python3 scripts/sync-website-tools.py` renders the directory on `features.html` and the category cards on `index.html` (the files keep their `.html` names on disk). Only `status: "source"` tools are public.

## URLs and discovery

- Public URLs are clean: `/`, `/features`, `/download`, `/about`. `vercel.json` sets `cleanUrls` (so `*.html` redirects permanently to the clean address, query strings kept) and `trailingSlash: false`. Internal links, canonical, `og:url`, JSON-LD and `sitemap.xml` all use clean URLs; `scripts/check-website.mjs` fails on any `.html` link.
- The creator section is `/about#creator` (permanent `id="creator"`). Every footer "Created by" link and the Person JSON-LD point to it; the sticky header is cleared by `scroll-padding-top` and smooth scrolling is disabled under reduced motion.
- Titles and descriptions are per page, in each `<head>`. `prepare-site.mjs` adds canonical, robots (`max-image-preview:large`), author and licence links, Open Graph/Twitter tags with image size and alt text. Preview builds are `noindex` and their `robots.txt` disallows everything.
- `llms.txt` is a plain summary for automated readers, kept in step with the pages; it does not affect ranking.
- No web app manifest: the site is not an installable app.

## Task pages

Each job people search for ("merge pdf offline", "heic to jpg", "extract audio from video") has a page generated from one entry in `website/guides.json`: slug, group, title, description, heading, a short answer, at-a-glance facts, steps, details and questions. `website/scripts/guides.mjs` writes the HTML, the list on `/features`, and the `llms.txt` entries; `prepare-site.mjs` adds the metadata and structured data (`HowTo` and `FAQPage` from the same steps and questions that are on the page). To add a page, add an entry, run `node website/scripts/prepare-site.mjs` (this rewrites the committed pages in place) and run the checks below. Every claim on a page must be checked against the engine or the Studio interface, not copied from marketing text. The search plan, with the intents behind each page and the tools that still have none, is in [seo-keywords.md](seo-keywords.md).

Checks (all part of `.github/workflows/website.yml`):

- `node scripts/check-website.mjs`: links, anchors, assets, release data.
- `node scripts/check-site-discovery.mjs`: canonical, robots, JSON-LD, sitemap, `llms.txt`, preview builds, title and description limits.
- `node scripts/check-seo.mjs`: page text and structure: heading order, image alt text and dimensions, internal links, orphan and copied-text detection, no hreflang, crawl rules.
- `node scripts/check-site-domain.mjs`: builds the site for the default and the `filewirl.app` addresses (see [domain-migration.md](domain-migration.md)).
- `node website/scripts/seo-validate.mjs`: title and description limits, JSON-LD `@id` references, schema properties, sitemap, robots, `llms.txt`, noindex 404 page, Open Graph image size.
- `npm test` in `website/`: Playwright and axe on every page, `scripts/failure-check.mjs` (broken, malformed, slow or tampered release data, unknown paths), the late-release-data layout-shift check, and `scripts/analytics-check.mjs` (GA4 loads only after Accept, never for No thanks or Do Not Track, under the real CSP), including every task page on a phone and a desktop, with no console errors or failed requests.

## Performance

Measured on the built site, served with Brotli, with Chromium throttled to a slow phone (412 px wide, 1.6 Mbit/s, 150 ms round trip, 4× slower CPU), median of five loads. The numbers are for comparison between builds, not a Lighthouse score.

| Page | Before (FCP / LCP) | After (FCP / LCP) |
| --- | --- | --- |
| Home | 1.2 s / 2.9 s | 0.8 s / 0.8 s |
| A task page | 0.8 s / 2.1 s | 0.5 s / 0.5 s |

What changed and why:

- **One stylesheet.** `styles.css` imports `palette.css` (shared with Studio) and `demo.css`. A browser finds an import only after downloading and parsing the first file, so the built site inlines both (the sources keep the imports; `palette.css` has not moved).
- **No font preload.** The 308 KB Mona Sans file competed with the stylesheet and the first screenshot for a slow connection. Text now draws at once in a fallback face scaled to Mona Sans's proportions (`size-adjust` and the ascent and descent overrides in `styles.css`), then swaps; the measured layout shift is 0 to 0.06. The font file is unchanged and still `font-display: swap`.
- **Headings are never invisible.** The headline, introduction and first screenshot used to fade in from opacity 0, and browsers do not count an element as painted until the fade ends, so the largest paint waited about two seconds. They now slide in without fading, and the largest paint is the first one.
- Already in place: scripts are `defer`red (only `theme.js`, 3 KB, runs before styles to avoid a flash of the wrong appearance); screenshots have explicit sizes, `srcset` and one high-priority image; the others are lazy.

Not done: critical CSS is not inlined (the whole sheet is about 13 KB compressed and arrives in one request), and the font is not subset because its licence reserves the name "Mona" for the unmodified font; a subset would have to be renamed.

## Dynamic bits

- **GitHub stars**: the hero tag reads `github-stats.json` (same origin; visitors never call GitHub). `.github/workflows/website-stats.yml` refreshes it at 05:17 and 17:17 UTC (or on manual dispatch) and commits only when the count changes, so it needs `main` to accept that bot push. If the file is missing or invalid the tag simply shows "Open source".
- **Wirl autoplay**: the home-page demo plays by itself once 60% of it is on screen, and each play picks a different demo (never the same twice in a row; the last one is remembered in `localStorage`). It does not autoplay under reduced motion or for automated browsers (`navigator.webdriver`); the Play control always works.
- **Download buttons**: `data-download` buttons link to the visitor's system on `/download`; they name the system only when `downloads.json` has a verified installer for it.
- **Wirl wheel**: six equal positions, as in the app: five actions for the sample PNG in default ranking order (Resize, WebP, JPEG, Compress, Make PDF) and More tools last, which makes no file in the demo.

## Design system

The visual design is the original Filewirl look (commit `d5ff63a`): Mona Sans, graphite bands that alternate light and dark, the lavender headline accent and the existing card, icon and button language. Tokens are in `styles.css`. Motion lives only inside `prefers-reduced-motion: no-preference` blocks. `palette.css`, `assets/fonts/mona-sans.woff2` and `appearance-reveal.js` are shared with Studio and must not move.

Refinements on top of that design are deliberately small: type is about 7% smaller, the hero carries the three-screen Studio showcase (Home, Convert images, Search; selectors below the image, cross-fading), and buttons, cards, navigation links, icons, social links and selectors share one restrained hover and press behaviour. The Download page keeps the platform picker and release-driven detail card; its rules sit at the end of `styles.css`.

`scripts/sync-website-tools.py` rewrites only the tool directory markers in `features.html` and `index.html`; it never touches styles or other markup.

## Assets

- **Font**: `assets/fonts/mona-sans.woff2`, the full variable Mona Sans (SIL OFL 1.1). The licence is in `assets/fonts/MonaSans-OFL.txt`.
- **Social preview**: `assets/og-image.jpg`, 1200×630, metadata stripped, resized from the supplied 1731×909 PNG, progressive JPEG at quality 84 (about 86 KB), with the same image on every page.
- **Screenshots**: `assets/shots/studio-{home,editor,search}-{light,dark}` in 960/1600/2560 widths, delivered with theme-aware `<picture>` elements and explicit dimensions. Only the first is high priority.

## Verified limits

- The current screenshots were captured with the browser harness at 1280×800 @2x, not as native 100% window captures. Replace them with native captures and regenerate the 960 variants when the app UI settles.
- Windows and Linux installers are listed from the v0.7.0 release (developer preview, unsigned); the page reads them from `downloads.json`. A full audit with evidence is in [website-verification.md](website-verification.md).
- `npm test` in `website/` runs Playwright and axe-core across 320–2560px in both themes.

## Release synchronisation

`.github/workflows/website-release-sync.yml` runs `scripts/make-downloads-json.py <tag>` when a release is published (or by hand with a tag). It rewrites `website/downloads.json`, `website/install.sh` and the install commands in the README and install guide from the release's own asset digests and commits them. Drafts and releases missing an installer for any system make the script fail, so nothing is committed and the page keeps its last known-good data. Pre-releases are marked `development` in the data.

Tools a version adds are listed in `website/upcoming-tools.json` and stay off the site until it is published. Wording and task pages that become true with a version live in `scripts/release_text/vX_Y_Z.py`; the sync applies them, regenerates the pages, runs the website and claims checks and commits everything it rewrote. `python3 scripts/simulate-release.py` rehearses this on a throwaway copy, and `claims.yml` runs it on every change. Editing a sentence that a pending release will replace makes that check fail until the release text matches again.

## Release-gate audits (manual, not in CI)

`website/scripts/website-audit.mjs` (Chromium, Firefox, WebKit, eight widths: overflow, clipped or overlapping text, console and network errors, links and anchors, tab order and focus rings, reduced motion), `axe-audit.mjs` and `lighthouse-audit.mjs` run against a production build served like the hosting (`site-server.mjs`). Results, limits and commands: [website-audit-v1.md](website-audit-v1.md). The 404 page is `website/404.html`; the build copies it and the host serves it with status 404 for unknown paths.

## Checking Analytics on the deployed site

`node website/scripts/live-check.mjs https://filewirl.app --analytics` loads the real site in Chromium with real Google endpoints, and checks that nothing reaches Google before Accept, that `gtag.js` and one `page_view` hit (HTTP 204) follow Accept, and that withdrawing clears the `_ga` cookies and stops hits. It sends a few real page views to the property, so run it sparingly.

Reasons a working setup can still look empty in GA4:

- **Consent.** Only visitors who press Accept are counted. Do Not Track and Global Privacy Control count as No (the footer says "Analytics off"). Brave and Firefox with strict protection send GPC by default.
- **Bot filtering.** Google drops traffic from headless browsers and crawlers, so automated tests never show up in reports.
- **Blockers.** Ad blockers and tracking protection block `googletagmanager.com`.
- **Batching.** After the first page of a visit the next `page_view` is held about 5 s by Google's own batching, and the previous page's `user_engagement` hit is sent when the visitor navigates.
- **Reports lag.** Realtime shows hits within about a minute; standard reports lag up to a day.

For a direct check, open `https://filewirl.app/?ga_debug=1` in a normal browser without tracking protection, choose **Accept analytics**, and watch **Admin > DebugView** in the GA4 property. `?ga_debug=1` only marks hits with `debug_mode`; it does not skip the consent banner.

