# Website performance (2026-12-16)

**All numbers are lab data** from a local server that applies the `vercel.json` headers and Brotli. There is **no field data**: no Chrome UX Report or real-user figures were available, so whether visitors meet the Core Web Vitals is unknown.

## Lighthouse 13.8.0 (`node scripts/lighthouse-audit.mjs`, simulated throttling)

Performance, Accessibility, Best Practices and SEO scored 100 on every row below, except one `/features` desktop run at Performance 99, which scored 100 on the rerun.

| Page | Mobile LCP / CLS / TBT | Desktop LCP / CLS / TBT |
| --- | --- | --- |
| `/` | 1.2 s / 0 / 60 ms | 0.3 s / 0 / 0 ms |
| `/features` | 1.0 s / 0 / 0 ms | 0.3 s / 0 / 0 ms |
| `/download` | 1.0 s / 0.004 / 20 ms | 0.3 s / 0 / 0 ms |
| `/merge-pdf` | 1.0 s / 0 / 0 ms | 0.4 s / 0 / 0 ms |
| `/docs` | 1.2 s / 0 / 40 ms | 0.4 s / 0 / 0 ms |
| `/filewirl-vs-ilovepdf` | 1.1 s / 0 / 0 ms | 0.5 s / 0 / 0 ms |

Targets (LCP 2.5 s, CLS 0.1) are met in the lab. The build measured has no analytics; with GA4 accepted, `gtag.js` adds third-party script that was not measured.

## Interaction delay (lab stand-in for INP)

Lighthouse does not measure INP. Scripted taps and typing in Chromium at 390 px with 4x CPU slowdown, longest interaction per page (Event Timing): `/features` 72 ms, `/` 40 ms, `/docs` 32 ms, `/download` 48 ms. This is a few scripted actions, not INP.

## Left as is

Unminified and partly unused CSS, one render-blocking stylesheet and short cache lifetimes are reported by Lighthouse as informational; none cost a score.

## Rerun 2026-12-17

Same method (lab data) after the second pass, on `/`, `/features`, `/download`, `/merge-pdf`, `/docs`, `/faq`, `/privacy`, `/filewirl-vs-ilovepdf` and `/compare`, mobile and desktop: 100 in all four categories. One mobile `/download` run scored 99 for blocking time while the machine was busy and 100 on its own. axe: 200 scans, 0 violations. Layout audit: Chromium 159 at eight widths with 0 issues (stopped after that, as Firefox was very slow); WebKit and Firefox at 390 and 1440 px with 0 issues. `content-audit.mjs` still lists four pages under 250 words (changelog, compare, download, offline-file-converters); they were not padded.
