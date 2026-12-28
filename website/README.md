# Website

The site at [filewirl.app](https://filewirl.app). Plain HTML, CSS and JavaScript, hosted on Vercel. `vercel.json` runs `node scripts/prepare-site.mjs .output`.

To work on it, serve this folder:

```sh
python3 -m http.server 4173
```

## Where the content comes from

| File | What it fills |
| --- | --- |
| `*.html` (home, features, download, about, privacy) | Written by hand. Title and description in each `<head>` feed the social tags, structured data and sitemap |
| `guides.json` | The task pages, such as `/merge-pdf` |
| `pages.json` | FAQ, comparisons, changelog and documentation |
| `tool-pages/*.txt` | The page for each tool under `/tools/` |
| `features.json` | The tool list, synced from the app's registry |
| `downloads.json` | Versions, sizes, checksums and installer links |
| `upcoming-tools.json` | Tools that are in the source but not in a release yet |

Run `node scripts/prepare-site.mjs` after editing any of the data files. It rewrites the generated pages in place, and those are committed. `python3 ../scripts/sync-website-tools.py` updates the tool directory.

Page addresses have no `.html`. `palette.css`, `appearance-reveal.js` and the Mona Sans font are shared with Studio, so don't move them.

## Releases

Nobody edits version numbers here. When a release is published, `website-release-sync.yml` reads its files, updates `downloads.json`, `install.sh`, the install commands and the documents, runs the checks and commits. Text that waits for a release is in `scripts/release_text/`.

`website-stats.yml` refreshes the star count twice a day.

## Checks

```sh
npm ci --ignore-scripts
npx playwright install chromium
npm test
```

From the root of the repository:

```sh
node scripts/check-website.mjs
node scripts/check-site-discovery.mjs
node scripts/check-seo.mjs
node scripts/check-release-claims.mjs
```

`scripts/website-audit.mjs`, `axe-audit.mjs` and `lighthouse-audit.mjs` take longer and are run by hand. `live-check.mjs` checks the deployed site; with `--analytics` it sends a few real page views.

## Analytics

Google Analytics is off unless `GA_MEASUREMENT_ID` is set, and then measures visits. Visitors whose time zone is in the EU, EEA, United Kingdom, Switzerland or Quebec, or says nothing about the place, are asked first in a small card, and so is any browser that sends Do Not Track or Global Privacy Control. Nothing loads from Google until they accept. Everyone can change the choice under Analytics choice in the footer, and it is remembered. The list and its reasons are at the top of `analytics.js`; India joins it on 13 May 2027. This is our reading of the rules, not legal advice. The other build settings are in `.env.example`.

## Assets

- Mona Sans is unmodified and under the SIL Open Font License. Don't subset it: the licence reserves its name for the original.
- Screenshots in `assets/shots` come from `scripts/capture-website-shots.mjs`. `manifest.json` records the version they show.
