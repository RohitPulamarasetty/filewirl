# Analytics verification (2026-12-16, consent research 2026-12-17)

GA4 is configured in production (the live HTML carries `ga-measurement-id` `G-86Z2J6KTBS`). The code is `website/analytics.js`.

## Consent decision

Google Analytics loads after the visitor opts in through **Analytics choice** in the footer. The choice is available on each page that includes analytics. The interface opens on request and supports Escape and focus return. The site uses the same opt-in flow across regions. The current GA4 configuration sets visitor and session cookies. The ICO's statistical exception excludes monitoring or tracking individual visitors, and the CNIL's audience measurement exemption limits how data is collected and reused. [ICO guidance](https://ico.org.uk/for-organisations/direct-marketing-and-privacy-and-electronic-communications/guidance-on-the-use-of-storage-and-access-technologies/what-are-the-exceptions/) · [CNIL guidance](https://www.cnil.fr/en/sheet-ndeg16-use-analytics-your-websites-and-applications).

| Option | Finding | Verdict |
| --- | --- | --- |
| Vercel Web Analytics without a banner, everywhere | No cookies; a visitor is a hash of the request, discarded after 24 hours; data is aggregate ([Vercel privacy](https://vercel.com/docs/analytics/privacy-policy)). But the EDPB reads Article 5(3) ePrivacy as covering JavaScript that makes the browser send data, cookies or not ([Guidelines 2/2023](https://www.edpb.europa.eu/system/files/2024-10/edpb_guidelines_202302_technical_scope_art_53_eprivacydirective_v2_en_0.pdf), paragraph 33). Exemptions are national: France exempts narrowly configured audience measurement and says most large services do not qualify ([CNIL](https://www.cnil.fr/en/sheet-ndeg16-use-analytics-your-websites-and-applications)). | Not clearly lawful across the EEA. Not done. |
| GA4 advanced consent mode (cookieless pings while denied) | Loads Google's tag and sends timestamp, user agent and referrer before any yes ([Google](https://developers.google.com/tag-platform/security/concepts/consent-mode)). | Sends data before consent. Not done. |
| Banner only for the EEA, UK and Switzerland, chosen by `x-vercel-ip-country` | The header exists on Vercel ([request headers](https://vercel.com/docs/headers/request-headers)) and could be read by Routing Middleware. It needs a legal decision on which countries may be measured without asking (others have their own rules), an "ask" default when unknown, and a new privacy text. IP location is also wrong for some VPN users. | Possible later; not the simplest lawful option. Not done. |
| UK only, default on | The ICO describes a statistical-purposes exception with clear information and a free, simple objection. It excludes monitoring or tracking individual visitors. | The current GA4 visitor identifiers lack an established basis for this exception. |

Numbers that need no script and no banner: installer downloads per release asset on GitHub, and search clicks in Search Console.

Vercel Web Analytics on the Hobby plan includes 50,000 events a month and a one-month window but no custom events ([pricing](https://vercel.com/docs/analytics/limits-and-pricing)), so it would also lose the download and install events below.

Consent Mode v2, basic mode: `gtag.js` is not loaded until Accept. `consent default` sets `ad_storage`, `ad_user_data`, `ad_personalization` and `analytics_storage` to denied, then only `analytics_storage` is granted. Google signals and ad personalisation are off. Do Not Track and Global Privacy Control count as No and beat a stored grant.

## Events

| Event | Parameters | When |
| --- | --- | --- |
| `page_view` (from `config`) | `content_group` (home, tool, docs, compare, release, download, about, privacy), page origin and path, referrer origin | once per page after consent |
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

The real tag configured on the public website was also exercised against a local build. Collection requests were intercepted and answered locally. The initial test exposed raw query values in Google's automatic page view and site-search events even though the site provided a sanitized `page_location`. The fix strips arbitrary query parameters and invalid anchors before loading the tag, preserves recognized navigation state, and skips measurement if a referring page discloses a query or an external path. The repeat check recorded one `page_view` and one `download_click` addressed to the configured property, with no raw query values. The tag also produced one automatic `scroll` event, which remains controlled through GA4. Ingestion, GA4 reports and DebugView require property access. The 404 page has no analytics.

## Account-side actions (cannot be done from the repository)

1. GA4 > Data streams > Enhanced measurement: turn it **off**. The site supplies its own page and download events. This removes automatic history-based page views, site search, scroll tracking, outbound clicks, and download events.
2. Register custom dimensions `placement`, `os`, `format`, `area`, `target`, `has_results`; mark `installer_download` and `download_click` as key events.
3. Confirm Google signals is off, set data retention, and accept Google's data processing terms.
4. Keep the privacy page in step with the retention chosen, and take legal advice if the consent policy is to change.
5. Optional, only with legal advice: Vercel > project > Analytics > Enable, add `/_vercel/insights/script.js` behind the same consent choice, and describe it on the privacy page. Nothing in the repository loads it today.

## What these numbers cannot include

Analytics is off until a visitor accepts, and stays off under Do Not Track or
Global Privacy Control. Brave, other tracker blockers and many extensions block
Google's tag even after acceptance. Visit and download-click counts are therefore
a lower bound of unknown size, and are not worked around. For download totals use
GitHub's release asset counts, which are aggregated by GitHub, include automated
downloads, and need nothing on the visitor's device.
