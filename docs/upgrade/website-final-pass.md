# Website improvement pass — draft review gate

The local starting branch was `codex/v1-product-quality`, with existing unpublished website and unrelated desktop changes. This website-only pass retains the existing editorial redesign and does not release v1.0. The public site remains keyed to the published 0.7.0 preview and 72 supported tools.

## Baseline and changes

The deployed editorial preview was inspected in desktop dark and phone light/dark. Its near-white title gradient, photographed fire inside the footer glyphs and compact directory cards motivated the changes. Mobile Features at 390px showed square 42px icons and no document overflow on that deployed baseline; the new design uses 46px slots and responsive min-heights. The production home contains initially invisible scroll-reveal content; the updated code never starts reveal content hidden.

The new gradient is a violet/blue/pink transition with distinct light and dark palettes; the footer uses layered CSS heat gradients and a glow instead of a photograph. A brief title scan and one-time footer heat animation have reduced-motion fallbacks. Original assets and logo remain unchanged. Font preload now precedes the blocking theme script on every generated route, with high fetch priority. This improves the cold-load path; a real cold-load visual test must still confirm whether the reported fallback flash is eliminated.

## Validation

Passed on this pass: website build, `node scripts/check-website.mjs`, `node scripts/check-site-discovery.mjs`, `node scripts/check-seo.mjs`, `node scripts/check-site-domain.mjs`, `node website/scripts/seo-validate.mjs`, `node website/scripts/claims-check.mjs`, and `node website/scripts/env-check.mjs`. 49 indexable pages and 49 structured graphs validated; 404 is noindex; 72 public tools and official logo unchanged. Static asset/navigation references and metadata validated, including 1200×630 OG image. No third-party image dependency added. No source credential values were added.

**Not a final sign-off:** local `npm test --prefix website`, render capture and cross-browser audit were blocked by the execution sandbox denying localhost listening and Chromium launch. The preview observations are baseline only, not screenshots of these local changes. Capture both before and after in a permitted runner, and inspect all routes before marking this ready. The screenshots utility accepts `WIDTHS` and `THEMES`; it defaults to 390, 768, 1024, 1440 and 1920 in both themes. In addition run `THEME=light node website/scripts/website-audit.mjs` and the corresponding dark run. Verify keyboard and touch interactions, reduced motion, contrast, image loading, performance and external links. No new native app screenshots were created.

## Search and analytics

The 96×96 official icon is linked by a stable root-relative PNG path, with the root ICO fallback; manifest and Organization logo are retained. Google's [favicon guidelines](https://developers.google.com/search/docs/appearance/favicon-in-search) require a crawlable square icon and home page, and recommend at least 48px. The site's crawler-facing files are internally consistent. Only a deployed URL inspection in Search Console can establish Googlebot's actual fetch/index status. Google determines result presentation; request recrawling after deploy, not repeated changes to the favicon URL.

Existing consent remains opt-in in the footer; no blocking banner. Existing live session has a configured GA4 measurement ID, one analytics.js and one Google tag; this does not prove fresh-session consent behavior or ingestion. UK/EEA rules and analytics exceptions vary; do not treat a visit as consent for GA4 cookies. [ICO guidance](https://ico.org.uk/for-organisations/direct-marketing-and-privacy-and-electronic-communications/guidance-on-the-use-of-storage-and-access-technologies/what-are-the-exceptions/) explains the restrictions. Run the intercepted-tag tests and check GA4 Enhanced Measurement (disable automatic duplicates), DebugView, Realtime, retention, and registered custom dimensions against [Google's DebugView guidance](https://support.google.com/analytics/answer/7201382). No property settings were changed.

## Route inventory

Static checks are not visual approval. All routes below are included in discovery, internal reference and metadata checks where applicable.

| Route | Work and inherited route design | Static | Local rendered review |
|---|---|---|---|
| `/` | Theme-aware headline gradient, safe reveal, Wirl/Studio workflow, footer heat lettering. | Pass | Pending |
| `/features` | Comfortable card spacing and square 46px icon slots; restore hover feedback. | Pass | Pending |
| `/download` | Preserved system-specific installer and SHA-256 guidance; shared appearance and footer. | Pass | Pending |
| `/about` | More concrete independent-project story, preview limitations, existing creator image. | Pass | Pending |
| `/privacy` | Preserved opt-in analytics disclosure and withdrawal controls; shared typography and touch targets. | Pass | Pending |
| `/compress-images` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/convert-images` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/heic-to-jpg` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/resize-images` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/remove-photo-metadata` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/images-to-pdf` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/merge-pdf` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/split-pdf` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/compress-pdf` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/pdf-to-jpg` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/protect-pdf` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/convert-documents` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/excel-and-csv` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/video-converter` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/audio-converter` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/zip-and-7z` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/unlock-pdf` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/organize-pdf` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/pdf-to-text` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/watermark-pdf` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/add-pdf-page-numbers` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/blur-and-redact-photos` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/watermark-photos` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/crop-images` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/png-to-ico` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/epub-converter` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/convert-presentations` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/json-yaml-converter` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/extract-audio-from-video` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/qr-code-generator` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/verify-file-checksum` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/find-duplicate-files` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/batch-rename-files` | Preserved task-specific steps, limitations, FAQs and related tools; shared reading rhythm, touch targets and safe motion. | Pass | Pending |
| `/filewirl-vs-ilovepdf` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/filewirl-vs-iloveimg` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/filewirl-vs-smallpdf` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/filewirl-vs-cloudconvert` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/filewirl-vs-pdf24` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/filewirl-vs-freeconvert` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/offline-file-converters` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/compare` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/docs` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/faq` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/changelog` | Preserved editorial navigation and sourced content; safe scroll motion, larger jump targets and reading rhythm. | Pass | Pending |
| `/404` | Stable favicon, early font, unchanged recovery links and no-index. | Pass | Pending |

## Deployed draft preview follow-up

Vercel deployed the draft branch. Chromium at 390px and 1440px opened all 50 routes in both themes: H1, footer and document-width checks passed (a transient Features navigation was repeated successfully). The homepage's initially missing image was the intentionally hidden output thumbnail without a source until a sample operation runs. Representative route families were also checked at 768 and 1024 in both themes. Visual snapshots confirmed the stronger gradient, CSS heat lettering, mobile comparison matrix and 46×46 operation icons; mobile navigation and theme changes worked. At 320px the new workflow comparison CTA overflowed by 13px in both themes; the follow-up CSS allows the label to wrap. A redeploy recheck is required. This is not equivalent to exhaustive screenshot review, full keyboard traversal, paint timings or cross-browser testing.

The first GitHub Website job reproduced the 320px overflow, corroborating the preview finding. Release claims also caught three stale literal replacements after copy edits. The release-copy migration now matches the current source, including the 210-query map. The release rehearsal simulates missing platform capability data only in its throwaway copy, just as it simulates installer hashes. Local `check-release-claims.mjs` and `simulate-release.py` now pass (55 routes and 87 tools in the synthetic rehearsal); no real 1.0.0 capability entry or release was published. Real release sync must still pass the verified-capabilities check.


## Final visual iteration (PR #144)
The three-copy homepage workflow cards were replaced with a five-row comparison of local versus hosted workflows, with the install trade-off and a link to Compare. About, Features, Docs, Download, FAQ, Changelog and all 33 guide routes now have distinct visual treatments or functional product diagrams. Compare pages retain sourced scope and limits; offline alternatives are distinguished from hosted services. The official logo and actual v0.3.0 capture provenance remain unchanged.

The deployed preview was opened at 390, 768, 1280 and 1920px in light and dark for all 50 routes: 400 heading/width checks passed. Representative page-family screenshots were visually inspected. CI captures all 400 viewports and full-page before/after representative pages. Refer to the PR description for archive links and final check status. Firefox and WebKit representative 12-route checks passed in the first iteration, as did Chromium browser/axe, keyboard/touch, reduced motion, intercepted analytics and release/security checks. A stats failure assertion matched ordinary homepage copy ("many"); it has been made specific to the actual counters, with stronger fallback text and hidden-count assertions.

Six cold-cache Chromium preview navigations observed a 200 font response and no HTTP resource errors, with DOMContentLoaded 325–1183 ms on the tested connection. This does not guarantee no font flash on slow networks or constitute a Lighthouse or field-CWV report. Production GA4 and navigation checks follow deployment. Search Console and historical real GA4 ingestion had already been verified; no property settings or consent defaults were changed. No desktop app release.

## Catalogue and download flow refinement

The live production page flow was reviewed across Home, Features, Docs, Compare, Changelog, About, Download, FAQ, Privacy, a PDF guide and a named comparison. The production Features directory still had hoverable cards without a destination. The registry publisher now attaches a published task guide to 33 relevant tools; both the pre-rendered catalogue and the filtered client-side catalogue render a keyboard-accessible whole-card link. The other cards remain informational rather than pointing to an unrelated guide. On the Download page, the checksum-verified terminal command remains available inside an optional native disclosure after the primary installer choice. The catalogue's initial group fade is removed so cards are legible as soon as they render; hover and focus feedback remain, with reduced-motion support.

Verified against the public GitHub Releases page on 19 December 2026: 0.7.0 remains the latest published preview, with macOS, Windows and Linux artifacts and the stated signing and codec limitations. The local production build and static checks passed: 49 pages, 2315 asset/navigation references, 72 released tools, 33 guide destinations, 49 structured graphs, content, release claims and SEO metadata. Live baseline measurements at 390px and 320px found no page-wide overflow on eleven principal/representative routes and confirmed the mobile navigation opens. These observations do not validate the new local rendering. This execution environment denied localhost listening and local-file browser navigation; run the updated browser/axe suite and inspect the deployed preview before merging. The existing working tree includes unrelated desktop changes and is left uncommitted.
