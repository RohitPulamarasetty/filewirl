# Product upgrade after 1.0.0: execution plan

Branch: `upgrade/product-2`, from `main` at 8afaca7. Baseline: 72 registered tools.
The v1.0.0 drafts are untouched except for joining the Windows and Linux files.

## Rules

- Offline processing only; no AI models, cloud services, GPU needs or paid APIs.
- No existing tool is removed. No new tool ships without real output verification.
- A visual signature is never presented as a cryptographic one.
- Redaction removes content; it never only covers it.

## Workstreams

| Wave | Stream | Scope | Report |
|---|---|---|---|
| 1 | Research | Competitors, feature-gap matrix | `competitor-gap-analysis.md` |
| 1 | Settings UI | Shared controls, applied to every workspace | `settings-ux-audit.md`, `wirl-studio-audit.md` |
| 1 | Website | SEO, keywords, comparisons, AEO/GEO, analytics, favicon, performance | `seo-audit.md`, `keyword-map.md`, `aeo-geo.md`, `analytics-verification.md`, `brand-visibility.md`, `website-performance.md`, `website-improvements.md` |
| 1 | Audit | Engine and desktop code, security, privacy (read-only) | `engineering-audit.md`, `security-privacy-audit.md` |
| 2 | PDF tools | Sign, fill and flatten forms, redact, annotate, header and footer, metadata removal, page size, compare | `new-tools.md` |
| 2 | File tools | Encrypt and decrypt, folder size, other accepted gaps | `new-tools.md` |
| 2 | Fixes | Findings from the audit | audit reports |
| 3 | Verification | Tool matrix, full tests, platforms, release readiness | `tool-inventory.md`, `tool-verification-matrix.md`, `cross-platform.md`, `testing.md`, `release-readiness.md` |

Reports live in `docs/upgrade/`.

## Deferred unless research changes the decision

- OCR: needs a bundled engine and language data, or three separate OS integrations.
- Certificate-based PDF signing and validation: needs a reviewed CMS implementation.
- PDF/A conversion: cannot be verified without a conformance validator.

## Next version

A minor release (1.1.0) if the new tools land without breaking settings or CLI compatibility.
