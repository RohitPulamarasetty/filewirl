# Website redesign tracker

The public site describes the published v0.7.0 release. Candidate v1.0.0 features and screenshots remain unpublished until release approval. This tracker covers the complete static site and is updated as each page family is reviewed.

| Page family | Source | Page count | Shared design review | Mobile and dark review | Content and claims | Final app screenshots | Remaining work |
| --- | --- | ---: | --- | --- | --- | --- | --- |
| Home | `website/index.html` | 1 | Earlier pass | Earlier pass | Release gated | Pending | Replace v0.3.0 app captures after final packaged app verification; assess final hero and product story. |
| Features and directory | `website/features.html`, `website/catalogue.js`, registry generator | 1 | Earlier pass | Earlier pass | 72 published tools | Pending | Compare every final tool/category description with shipped capabilities. |
| Downloads | `website/download.html`, `website/app.js`, `website/downloads.json` | 1 | Earlier pass | Earlier pass | Published installers only | N/A | Recheck package names, checksums, requirements and fallback states from final release artifacts. |
| Task guides | `website/guides.json`, `website/scripts/guides.mjs` | 33 | Earlier pass | Earlier pass | Published tools only | Pending | Review guides against final tool UI and platform capability matrix; replace screenshots where they aid instruction. |
| Docs, FAQ and changelog | `website/pages.json`, `website/scripts/content.mjs` | 3 | Earlier pass | Earlier pass | Published release only | Pending | Verify final install and UI instructions; add a v1.0.0 entry only when release is approved. |
| Comparisons and offline guide | `website/pages.json`, `website/scripts/content.mjs` | 8 | Earlier pass | Earlier pass | Dated sources | Pending | Refresh dated competitor sources and cite testable capability differences. |
| About and privacy | `website/about.html`, `website/privacy.html` | 2 | Earlier pass | Earlier pass | GA4 opt-in documented | N/A | Recheck privacy text against final site analytics configuration and app telemetry. |
| Error page | `website/404.html` | 1 | Reviewed | Pending | N/A | N/A | Verify return paths, visual layout, keyboard order and no analytics at phone and desktop widths. |

## Shared systems

| System | Current status | Next verification |
| --- | --- | --- |
| Typography, colour, layout and navigation | Earlier shared CSS/navigation pass is present but needs final visual assessment with new product captures. | Review all page families at 320, 390, 768, 1024, 1440 and 1920 px, both themes and reduced motion. |
| Accessibility | Browser and axe checks exist. Empty-alt audit had an unconditional bypass, now removed. | Run full browser/layout audit; inspect keyboard and screen-reader semantics of navigation, filters and downloads. |
| Search visibility | 210 mapped queries, metadata, sitemap, JSON-LD and competitor pages have existing checks. | Run claims, SEO and content checks after final copy edits; compare claims to published release only. |
| Analytics | GA4 loads only on opt-in and respects privacy controls. | Run automated analytics suite and real-tag intercepted request check; separately verify GA4 property settings. |
| Format capability statements | The docs format table now reads explicit published-release HEIC platform support from `website/release-capabilities.json`. | Verify every capability on each platform for v1.0.0 and add a version entry before publishing; avoid inferring support from unrelated tool presence. |
| App screenshots | Current manifest identifies genuine v0.3.0 packaged-app captures. | Capture the final packaged application in relevant workspace states; record commit, version, theme and source in manifest before any website replacement. |

## Current verification

- `npm test --prefix website`: passed the browser, analytics, failure, environment and release-claims suites. The browser matrix includes all 33 guides and 11 content pages in light and dark at phone and desktop widths.
- `node website/scripts/seo-validate.mjs`: 49 indexed pages, metadata and structured-data checks passed.
- `BROWSERS=chromium WIDTHS=390 node website/scripts/website-audit.mjs`: 50 pages, 1,706 keyboard tab stops, reduced motion, link and layout checks; zero reported issues after the decorative-image audit correction.
- The full cross-browser, multiwidth audit and final packaged-app screenshot pass remain pending.

Completion requires final page-by-page visual inspection, local cross-browser checks, verified release claims and candidate screenshot provenance. Passing existing tests alone does not mark a page family complete.
