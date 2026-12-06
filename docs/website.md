# Website

Static, buildless site in `website/` (HTML, CSS, vanilla JS), deployed on Vercel.
`vercel.json` runs `node scripts/prepare-site.mjs .output`.

## Sources of truth

- **Page titles and meta descriptions** live in each page's `<head>`. `scripts/prepare-site.mjs` reads them to generate canonical, Open Graph/Twitter tags, JSON-LD (SoftwareApplication, WebSite, WebPage, BreadcrumbList, Person, FAQPage), `sitemap.xml` and `robots.txt`. Preview builds are `noindex`.
- **Release data** is `website/downloads.json` (schema 2). Versions, sizes and installer links are never hardcoded in pages. Only artifacts that are `verified`, have a SHA-256 and live under this repository's GitHub Releases are offered; a system without one is shown as unavailable.
- **Tool catalogue** is `website/features.json`. `python3 scripts/sync-website-tools.py` renders the directory on `features.html` and the category cards on `index.html`. Only `status: "source"` tools are public.

## Design system

The visual design is the original Filewirl look (commit `d5ff63a`): Mona Sans, graphite bands that alternate light and dark, the lavender headline accent and the existing card, icon and button language. Tokens are in `styles.css`. Motion lives only inside `prefers-reduced-motion: no-preference` blocks. `palette.css`, `assets/fonts/mona-sans.woff2` and `appearance-reveal.js` are shared with Studio and must not move.

Refinements on top of that design are deliberately small: type is about 7% smaller, the hero carries the three-screen Studio showcase (Home, Convert images, Search; selectors below the image, cross-fading), and buttons, cards, navigation links, icons, social links and selectors share one restrained hover and press behaviour. The Download page keeps the platform picker and release-driven detail card; its rules sit at the end of `styles.css`.

`scripts/sync-website-tools.py` rewrites only the tool directory markers in `features.html` and `index.html`; it never touches styles or other markup.

## Assets

- **Font**: `assets/fonts/mona-sans.woff2`, the full variable Mona Sans (SIL OFL 1.1). The licence is in `assets/fonts/MonaSans-OFL.txt`.
- **Social preview**: `assets/social-preview.jpg`, 1200×630, metadata stripped, made from the supplied PNG without modifying it.
- **Screenshots**: `assets/shots/studio-{home,editor,search}-{light,dark}` in 960/1600/2560 widths, delivered with theme-aware `<picture>` elements and explicit dimensions. Only the first is high priority.

## Verified limits

- The current screenshots were captured with the browser harness at 1280×800 @2x, not as native 100% window captures. Replace them with native captures and regenerate the 960 variants when the app UI settles.
- Windows and Linux installers are not published; the download page says so.
- `npm test` in `website/` runs Playwright and axe-core across 320–2560px in both themes.
