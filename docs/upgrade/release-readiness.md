# Release readiness

**Decision: not ready to release.** Ready for review and CI.

## Version

1.0.0, which `VERSION` already holds. It ships everything since 0.7.0: 15 new tools and several settings are added; nothing is removed.

## Totals

- Tools: 72 in 0.7.0, 87 in 1.0.0.
- Keyword targets: 206 before publishing, search volume not measured.

## Blockers for 1.0.0

1. No Windows or Linux run of the new tools.
2. The new screens have never been used in a real app window.
3. No install or upgrade test of a build that contains the new tools.

## Open findings

- Spreadsheets past 20 million cells or 256 MB of text are now refused.
- The macOS app's windows were not exercised after the audit fixes.
- Redaction removes marked areas only; the same words elsewhere stay.
- Release binary size after adding `ebur128` was not measured.
- Code signing, notarisation and licence review remain open, as before.

## Deferred features

OCR, certificate signatures, signature validation, PDF/A and burned-in subtitles.
Reasons are in [deferred-tools.md](deferred-tools.md).

## Account actions for the owner

1. Merge and deploy the website.
2. GA4: turn off the enhanced-measurement events that duplicate the site's own, register the custom
   dimensions and key events. See [analytics-verification.md](analytics-verification.md).
3. Search Console and Bing: verify the domain and submit the sitemap.
