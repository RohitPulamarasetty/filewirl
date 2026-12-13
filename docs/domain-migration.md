# Moving the website to filewirl.app

The site address is a build setting, not text scattered through the pages.

| Variable | Needed | Purpose |
| --- | --- | --- |
| `SITE_URL` | for the new domain | Public address, `https://filewirl.app`. Rewrites canonical links, Open Graph, structured data, sitemap, robots.txt and `llms.txt`. Must be https. Default: `origin` in `website/site-config.json`. |
| `GA_MEASUREMENT_ID` | optional | GA4 ID (`G-XXXXXXXXXX`). Production builds only. Adds a consent banner and `analytics.js`; nothing loads from Google until the visitor accepts (Do Not Track and Global Privacy Control count as no). Events: page views, `download_click` and `install_command_copy`, each with an operating system only. Leave empty to keep analytics off. `website/vercel.json` already allows the Google hosts in its content policy. |
| `GOOGLE_SITE_VERIFICATION` | optional | The `content` value of Search Console's HTML tag. Production builds only. Not needed with DNS verification. |

Set them in the hosting dashboard (Production) and redeploy. None is a secret. See `website/.env.example`.

## Launch gates (do these in order)

1. Add `filewirl.app` to the hosting project and set its DNS records. Wait for HTTPS to be issued.
2. Check `https://filewirl.app/`, `/download`, `/install.sh` and `/downloads.json` load over HTTPS.
3. Set `SITE_URL=https://filewirl.app`, redeploy, and check the canonical tag, sitemap and robots.txt name the new domain.
4. Only then change the things that still name `filewirl.vercel.app` on purpose:
   - the install commands in `website/downloads.json`, `README.md` and `docs/installation.md`. They contain the SHA-256 of `website/install.sh`, so editing the script changes the digest: regenerate with `scripts/make-downloads-json.py` and rerun the install-command workflow.
   - the links compiled into the app (`updates.rs`, `workspace.rs`, `App.svelte`). Already installed copies keep the old address, so keep the old domain working.
5. Redirect the old domain to the new one with a permanent redirect that keeps path and query (in Vercel: a domain redirect to `filewirl.app`, status 308). Do this last, after step 4 is released.
6. Search Console: add `filewirl.app` as a **Domain** property (DNS TXT record, covers every subdomain and protocol) or a URL-prefix property (HTML tag via `GOOGLE_SITE_VERIFICATION`). Submit `https://filewirl.app/sitemap.xml`. Use the Change of Address tool on the old property once the 308 redirects are live. A configured tag does not mean the property is verified; only Search Console says so.

Until step 3 is done, nothing in the app or installers depends on the new domain.

## Checking it without deploying

`node scripts/check-site-domain.mjs` builds the site into temporary folders three ways and verifies the result. It runs in CI with the other website checks.

- **Default** (no variables): every canonical, `og:url`, `og:image`, structured-data `@id`, sitemap entry, `robots.txt` sitemap line and `llms.txt` link uses the origin in `website/site-config.json`, and none of the optional tags appear.
- **`SITE_URL=https://filewirl.app`** with `GOOGLE_SITE_VERIFICATION` and `GA_MEASUREMENT_ID`: the same files all use the new origin, the verification tag and the analytics tag appear on every page, and the only files that still name the old address are `downloads.json` and `install.sh`, which carry the install commands on purpose (step 4 above). A path or query on `SITE_URL` is ignored.
- **Preview** (`VERCEL_ENV=preview`): `noindex`, `Disallow: /`, and neither optional tag, whatever domain is set.
- **Mistakes** fail the build: a non-https `SITE_URL`, a malformed measurement ID, and a verification token that is not a plain token.

What it cannot show: whether the domain is attached to the project, whether DNS and HTTPS are ready, or whether Search Console has verified the property. Those are the launch gates above.
