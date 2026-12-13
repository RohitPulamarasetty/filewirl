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
- Windows and Linux installers are not published; the download page says so.
- `npm test` in `website/` runs Playwright and axe-core across 320–2560px in both themes.

## Release synchronisation

`.github/workflows/website-release-sync.yml` runs `scripts/make-downloads-json.py <tag>` when a release is published (or by hand with a tag). It rewrites `website/downloads.json`, `website/install.sh` and the install commands in the README and install guide from the release's own asset digests and commits them. Drafts and releases missing an installer for any system make the script fail, so nothing is committed and the page keeps its last known-good data. Pre-releases are marked `development` in the data.
