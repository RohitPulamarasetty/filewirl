# Favicon and brand (2026-12-16)

## Live site before this branch

| Path | Status | Type |
| --- | --- | --- |
| `/favicon.ico` | 404 | text/html |
| `/apple-touch-icon.png` | 404 | text/html |
| `/site.webmanifest` | 404 | text/html |
| `/assets/filewirl.ico` | 200 | image/vnd.microsoft.icon |
| `/assets/filewirl-96.png`, `-192.png` | 200 | image/png |
| `/assets/og-image.jpg` | 200 | image/jpeg |
| `/robots.txt`, `/llms.txt`, `/sitemap.xml` | 200 | text/plain, text/plain, application/xml |

## Fixed (verified in the local build; recheck after deployment)

- `/favicon.ico` (the official multi-size ICO) and `/apple-touch-icon.png` (180x180) at the root.
- `assets/filewirl-48.png`, `-96.png` and `-512.png`; `site.webmanifest` (`display: browser`, not an installable app).
- Organization node with the 512 px logo, publisher of the WebSite node; SoftwareApplication unchanged apart from following the release data.
- Raster sizes are made by resizing the official source `assets/brand/filewirl-logo-source.png`; the logo is not redrawn or recoloured.

## Open

- No SVG favicon: there is no official vector logo, and wrapping the raster or tracing it would add nothing or alter the mark.
- How and when a search engine shows the icon or site name is its decision. After deployment, request indexing of `/` in Search Console and check the icon in a few days or weeks.
- Claiming the name on other services, and any profile pages to list under `sameAs`, are owner decisions.
