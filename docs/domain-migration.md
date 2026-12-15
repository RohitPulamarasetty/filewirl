# Moving the website to filewirl.app

The site address is a build setting, not text scattered through the pages.

| Variable | Needed | Purpose |
| --- | --- | --- |
| `SITE_URL` | for the new domain | Public address, `https://filewirl.app`. Rewrites canonical links, Open Graph, structured data, sitemap, robots.txt and `llms.txt`. Must be https. Default: `origin` in `website/site-config.json`. |
| `GA_MEASUREMENT_ID` | optional | GA4 ID (`G-XXXXXXXXXX`). Production builds only. Adds a consent banner and `analytics.js`; nothing loads from Google until the visitor accepts (Do Not Track and Global Privacy Control count as no). Events: page views, `download_click` and `install_command_copy`, each with an operating system only. Leave empty to keep analytics off. `website/vercel.json` already allows the Google hosts in its content policy. |
| `GOOGLE_SITE_VERIFICATION` | optional | The `content` value of Search Console's HTML tag. Production builds only. Not needed with DNS verification. |

Set them in the hosting dashboard (Production) and redeploy. None is a secret. See `website/.env.example`.

## Status (15 December 2026)

Done and verified against the live deployment (see the audit tracker):

- `filewirl.app` resolves, serves over HTTPS (Let's Encrypt certificate) and is the production domain in Vercel with `SITE_URL=https://filewirl.app` and a GA4 measurement ID. Search Console is verified through DNS, so `GOOGLE_SITE_VERIFICATION` is not set.
- `filewirl.vercel.app` answers every path with a permanent redirect (308) to the same path and query on `filewirl.app`, including `/install.sh` and `/downloads.json`. Installed copies of Studio never fetch anything from the website: updates come from the GitHub release feed, so they are unaffected. Install commands printed in older releases use `curl -fsSL`, which follows the redirect.
- The repository names `filewirl.app` everywhere: `website/site-config.json`, the source pages, `llms.txt`, sitemap, robots.txt, install script and commands (the script's SHA-256 changed, and `scripts/make-downloads-json.py --sync` rewrote every command that pins it), the links compiled into Studio and the website-release-sync workflow.
- An install command copied from before this change pins the old script digest. It fails its checksum safely and says so; the download page and README carry the new command.

Remaining outside the repository: `www.filewirl.app` has no DNS record; add a CNAME to the hosting provider if that address should work.

## Checking it without deploying

`node scripts/check-site-domain.mjs` builds the site into temporary folders three ways and verifies the result. It runs in CI with the other website checks.

- **Default** (no variables): the configured origin is `https://filewirl.app`; every canonical, `og:url`, `og:image`, structured-data `@id`, sitemap entry, `robots.txt` sitemap line and `llms.txt` link uses the origin in `website/site-config.json`, and none of the optional tags appear.
- **`SITE_URL` set to another https host** (the test uses `https://staging.example.org`) with `GOOGLE_SITE_VERIFICATION` and `GA_MEASUREMENT_ID`: the same files all use the new origin, the verification tag and the analytics tag appear on every page, and the only files that still name the old address are `downloads.json` and `install.sh`, which carry the install commands on purpose (step 4 above). A path or query on `SITE_URL` is ignored.
- **Preview** (`VERCEL_ENV=preview`): `noindex`, `Disallow: /`, and neither optional tag, whatever domain is set.
- **Mistakes** fail the build: a non-https `SITE_URL`, a malformed measurement ID, and a verification token that is not a plain token.

What it cannot show: whether the domain is attached to the project, whether DNS and HTTPS are ready, or whether Search Console has verified the property. Those are the launch gates above.
