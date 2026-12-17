# SEO audit (2026-12-16)

Official origin: `https://filewirl.app` (answers 200; `filewirl.vercel.app` answers 308 to it).

## Checked by script, on the built site

| Item | Result | Script |
| --- | --- | --- |
| Unique titles and descriptions, length limits | 49 pages | `website/scripts/seo-validate.mjs` |
| Canonical equals the clean URL; Open Graph and Twitter tags with alt | pass | same |
| One JSON-LD graph per page, every `@id` resolves (WebSite, Organization, SoftwareApplication, WebPage, BreadcrumbList; HowTo and FAQPage on task pages only) | pass | same, `check-site-discovery.mjs` |
| Sitemap lists every page once, no `.html`, no 404; robots names it | pass | `check-seo.mjs` |
| Heading order, image alt and dimensions, orphan and copied-text checks | pass | `check-seo.mjs` |
| Internal links and anchors | pass | `check-website.mjs`, `claims-check.mjs` |
| Preview builds are `noindex` | pass | `check-site-discovery.mjs` |

Added: breadcrumbs on the new pages (Compare parent for comparisons), Organization node, `content-group` meta, keyword map ([keyword-map.md](keyword-map.md), 206 queries).

## Findings

- Before this branch `/favicon.ico`, `/apple-touch-icon.png` and a manifest answered 404 on the live site.
- One Open Graph image (1200x630) serves every page. Per-page images were not made.
- Comparison pages are one per competitor with different facts; there are no city, format-pair or other doorway pages.

## Not verified

No Search Console or keyword-tool data; no Rich Results Test or schema.org validator (online submissions); rankings and index status unknown.

## Account-side, for the owner

1. Verify `filewirl.app` in Google Search Console (`GOOGLE_SITE_VERIFICATION` or DNS) and submit `https://filewirl.app/sitemap.xml`; same in Bing Webmaster Tools.
2. Run the Rich Results Test on `/`, `/merge-pdf` and `/filewirl-vs-ilovepdf` after deployment.
3. Re-read competitor sources periodically and update the check date in `website/pages.json`.

## Rechecked 2026-12-17

Canonicals, sitemap, robots, JSON-LD, icons and internal links pass on the rebuilt site; external links answer (see [website-improvements.md](website-improvements.md)). Keyword targets were checked against page text ([keyword-map.md](keyword-map.md)).
