# Analytics verification (2026-12-16)

GA4 is configured in production (the live HTML carries `ga-measurement-id` `G-86Z2J6KTBS`). The code is `website/analytics.js`.

## Consent decision

**Consent before load, for every visitor.** The site is static: it has no server code and no reliable signal for the visitor's country. Time zone and language are guesses, and a wrong guess would track someone in the EEA, UK or Switzerland without consent. So there is no "analytics without a banner" region.

To change this, the owner would need a country signal at the edge (for example Vercel Routing Middleware reading `x-vercel-ip-country`), a legal view of which countries need no banner, a default of "ask" when the country is unknown, and a new privacy text. None of that is built.

Consent Mode v2, basic mode: `gtag.js` is not loaded until Accept. `consent default` sets `ad_storage`, `ad_user_data`, `ad_personalization` and `analytics_storage` to denied, then only `analytics_storage` is granted. Google signals and ad personalisation are off. Do Not Track and Global Privacy Control count as No and beat a stored grant.

## Events

| Event | Parameters | When |
| --- | --- | --- |
| `page_view` (from `config`) | `content_group` (home, tool, docs, compare, release, download, about, privacy), `page_location` without query or fragment except `utm_*` | every page |
| `download_click` | `placement` | link to `/download` from another page |
| `installer_download` | `os`, `format` | installer on GitHub Releases |
| `release_link_click` | none | release list or release page |
| `os_select` | `os` | visitor picks a system |
| `tool_search` | `has_results` | once per page; the words are not sent |
| `nav_click` | `area`, `target` (the site's own link) | other header and footer links |
| `install_command_copy` | `os` | copy button |

A click produces one event. Tool, docs, comparison and release visits are the `content_group` of `page_view`, not extra events.

## Test evidence

`node website/scripts/analytics-check.mjs` (Playwright, Chromium; Google hosts intercepted, `gtag.js` replaced by a stand-in): no request, storage or cookie before a choice; decline, DNT and GPC stay silent; consent default precedes config; one `config`; the exact event list for search, navigation, download, release, system and installer clicks; no typed text or query string in the data layer or in requests; content groups; withdrawal deletes the cookies and stops hits; default builds contain no analytics.

Not verified: real `gtag.js` behaviour, GA4 reports and DebugView. `live-check.mjs --analytics` was not run (it sends real hits, and this branch is not deployed). The 404 page sends nothing.

## Account-side actions (cannot be done from the repository)

1. GA4 > Data streams > Enhanced measurement: turn **off** "Page changes based on browser history events" (the tool filter rewrites the address and would add page views), "Site search" (it can read query text), and "Outbound clicks" and "File downloads" (they duplicate the events above and send link addresses).
2. Register custom dimensions `placement`, `os`, `format`, `area`, `target`, `has_results`; mark `installer_download` and `download_click` as key events.
3. Confirm Google signals is off, set data retention, and accept Google's data processing terms.
4. Keep the privacy page in step with the retention chosen, and take legal advice if the consent policy is to change.
