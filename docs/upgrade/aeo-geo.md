# Answer engines and generative search (2026-12-16)

No search or AI product documents a ranking benefit for any of this. It makes the facts easy to quote correctly.

- **Direct answers.** `/faq` answers each question in the first sentence; task pages keep a short answer, facts, steps and questions; each comparison opens with "The short answer".
- **Steps and troubleshooting.** `/docs` covers install, first run, where results go, system differences and common failures.
- **Supported formats.** A table on `/docs` is generated from the tool registry's input formats, with HEIC marked macOS.
- **Consistent facts.** One source each: version and installers from `downloads.json`, tool count from the registry. `claims-check.mjs` fails on a different version, a wrong count, or words for unreleased work.
- **`llms.txt`.** Kept as an optional convention, now with the documentation and comparison pages. It does not influence ranking and the file says so.
- **Limits stated plainly.** No OCR, no web or phone version, preview, unsigned installers: repeated where a reader would otherwise assume them.
- **Structured data.** HowTo and FAQPage only on task pages, built from the visible text. `/faq` carries no FAQPage markup, keeping the site's existing rule. No ratings or reviews.

## Comparison sources (read 2026-12-16)

iLovePDF pricing, desktop and security pages; iLoveIMG home and FAQ; Smallpdf PDF reader page and "Is Smallpdf safe?"; CloudConvert pricing and privacy; PDF24 Creator and online tools; FreeConvert pricing and privacy; PDFsam Basic, HandBrake, ImageMagick and LibreOffice home pages. Links are on each page.

Weaker evidence, worth a manual look: Smallpdf's pricing page returned no text to the fetcher, so no Smallpdf price or daily number is stated, and its "paid Pro plan" and e-signature points rest on its other pages. Prices shown by iLovePDF are regional, so none are quoted. The LibreOffice page does not list systems, and the site says to see its requirements. CloudConvert's and FreeConvert's "Office to PDF" and format breadth are stated only as far as their pricing pages show.
