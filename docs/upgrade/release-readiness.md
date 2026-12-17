# Release readiness

**Decision: not ready to release.** Ready for review and CI.

## Version

1.1.0. Nine tools and several settings are added; nothing is removed. `VERSION` is not bumped yet.
The unpublished v1.0.0 draft was built from `main` at 8afaca7 and contains none of this work.

## Totals

- Tools: 72 before, 81 after.
- Keyword targets: 206, search volume not measured.

## Blockers for 1.1.0

1. No Windows or Linux run of any of this branch.
2. The new screens have never been used in a real app window.
3. No install or upgrade test of a build from this branch.
4. README and release documentation still describe 72 tools.

## Open findings

- A small crafted XLSX or ODS may make the spreadsheet reader allocate gigabytes (read in code, not measured).
- The Swift app was not audited.
- Redaction removes marked areas only; the same words elsewhere stay.
- Release binary size after adding `ebur128` was not measured.
- Code signing, notarisation and licence review remain open, as for 1.0.0.

## Deferred features

OCR, certificate signatures, PDF/A, PDF repair, visual PDF comparison, subtitles, barcodes, SVG optimisation.
Reasons are in [competitor-gap-analysis.md](competitor-gap-analysis.md).

## Account actions for the owner

1. Merge and deploy the website.
2. GA4: turn off the enhanced-measurement events that duplicate the site's own, register the custom
   dimensions and key events. See [analytics-verification.md](analytics-verification.md).
3. Search Console and Bing: verify the domain and submit the sitemap.
