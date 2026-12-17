# Analytics verification (2026-12-16, consent research 2026-12-17)

GA4 is configured in production (the live HTML carries `ga-measurement-id` `G-86Z2J6KTBS`). The code is `website/analytics.js`.

## Consent decision

**Keep consent before load, for every visitor.** Researched 2026-12-17 from the sources below. This is engineering research, not legal advice.

| Option | Finding | Verdict |
| --- | --- | --- |
| Vercel Web Analytics without a banner, everywhere | No cookies; a visitor is a hash of the request, discarded after 24 hours; data is aggregate ([Vercel privacy](https://vercel.com/docs/analytics/privacy-policy)). But the EDPB reads Article 5(3) ePrivacy as covering JavaScript that makes the browser send data, cookies or not ([Guidelines 2/2023](https://www.edpb.europa.eu/system/files/2024-10/edpb_guidelines_202302_technical_scope_art_53_eprivacydirective_v2_en_0.pdf), paragraph 33). Exemptions are national: France exempts narrowly configured audience measurement and says most large services do not qualify ([CNIL](https://www.cnil.fr/en/sheet-ndeg16-use-analytics-your-websites-and-applications)). | Not clearly lawful across the EEA. Not done. |
| GA4 advanced consent mode (cookieless pings while denied) | Loads Google's tag and sends timestamp, user agent and referrer before any yes ([Google](https://developers.google.com/tag-platform/security/concepts/consent-mode)). | Sends data before consent. Not done. |
| Banner only for the EEA, UK and Switzerland, chosen by `x-vercel-ip-country` | The header exists on Vercel ([request headers](https://vercel.com/docs/headers/request-headers)) and could be read by Routing Middleware. It needs a legal decision on which countries may be measured without asking (others have their own rules), an "ask" default when unknown, and a new privacy text. IP location is also wrong for some VPN users. | Possible later; not the simplest lawful option. Not done. |
| UK only, without a banner | The ICO describes a statistical-purposes exception with clear information and a free, simple objection ([ICO](https://ico.org.uk/for-organisations/direct-marketing-and-privacy-and-electronic-communications/guidance-on-the-use-of-storage-and-access-technologies/what-are-the-exceptions/)). | Depends on the row above. |

Numbers that need no script and no banner: installer downloads per release asset on GitHub, and search clicks in Search Console.

Vercel Web Analytics on the Hobby plan includes 50,000 events a month and a one-month window but no custom events ([pricing](https://vercel.com/docs/analytics/limits-and-pricing)), so it would also lose the download and install events below.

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
5. Optional, only with legal advice: Vercel > project > Analytics > Enable, add `/_vercel/insights/script.js` behind the same consent choice, and describe it on the privacy page. Nothing in the repository loads it today.
