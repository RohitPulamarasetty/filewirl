// Read-mostly checks of a deployed site (default https://filewirl.app):
// DNS/HTTPS responses, headers, sitemap URLs against canonicals, redirects from
// the old host, and the real Google Analytics flow with consent. The analytics
// part loads the real tag once after Accept, so it sends a few real page-view
// hits to the configured property; it never runs unless --analytics is given.
import assert from "node:assert/strict";
import { chromium } from "playwright";
const base = (process.argv.find((a) => a.startsWith("http")) ?? "https://filewirl.app").replace(/\/$/, "");
const withAnalytics = process.argv.includes("--analytics");
const get = (url, init) => fetch(url, { redirect: "manual", ...init });
const results = [];
const ok = (what) => results.push(what);

// Pages and sitemap
const sitemap = await (await get(`${base}/sitemap.xml`)).text();
const urls = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
assert.ok(urls.length > 30, "sitemap has pages");
for (const u of urls) assert.ok(u.startsWith(base + "/"), `sitemap URL on ${base}: ${u}`);
const bad = [];
for (const u of urls) {
  const r = await get(u);
  if (r.status !== 200) { bad.push(`${u} ${r.status}`); continue; }
  const html = await r.text();
  const canonical = html.match(/<link rel="canonical" href="([^"]+)"/)?.[1];
  if (canonical !== u) bad.push(`${u} canonical ${canonical}`);
  if (/noindex/.test(html.match(/<meta name="robots" content="([^"]+)"/)?.[1] ?? "")) bad.push(`${u} is noindex`);
}
assert.deepEqual(bad, [], bad.join("\n"));
ok(`sitemap: ${urls.length} URLs, all 200, canonical equals URL, indexable`);
const robots = await (await get(`${base}/robots.txt`)).text();
assert.ok(robots.includes(`Sitemap: ${base}/sitemap.xml`) && !/Disallow: \/\s*$/m.test(robots));
ok("robots.txt allows crawling and names the sitemap");
const llms = await (await get(`${base}/llms.txt`)).text();
assert.ok(!llms.includes("vercel.app") && llms.includes(base));
ok("llms.txt uses the production domain");
const missing = await get(`${base}/no-such-page-xyz`);
assert.equal(missing.status, 404);
ok("unknown path returns 404");
const head = await get(base + "/");
for (const h of ["strict-transport-security", "content-security-policy", "x-content-type-options", "referrer-policy"]) assert.ok(head.headers.get(h), `header ${h}`);
ok("security headers present");
const dl = await (await get(`${base}/downloads.json`)).json();
assert.ok(dl.platforms?.length >= 3, "download metadata lists platforms");
ok(`downloads.json lists ${dl.platforms.length} platforms`);

// Old host redirects permanently and keeps path and query
for (const p of ["/", "/download?x=1", "/install.sh", "/downloads.json", "/merge-pdf"]) {
  const r = await get(`https://filewirl.vercel.app${p}`);
  assert.equal(r.status, 308, `old host ${p}`);
  assert.equal(r.headers.get("location"), base + p, `old host ${p} location`);
}
ok("filewirl.vercel.app answers 308 to the same path and query");

if (withAnalytics) {
  const browser = await chromium.launch();
  const context = await browser.newContext();
  const page = await context.newPage();
  const google = [];
  page.on("request", (r) => { if (/google|gtag|doubleclick/.test(new URL(r.url()).hostname)) google.push(r.url()); });
  await page.goto(base + "/", { waitUntil: "networkidle" });
  const id = await page.getAttribute('meta[name="ga-measurement-id"]', "content");
  assert.ok(/^G-[A-Z0-9]+$/.test(id), "measurement ID in page");
  assert.deepEqual(google, [], "no Google request before consent");
  assert.equal((await context.cookies()).filter((c) => c.name.startsWith("_ga")).length, 0, "no _ga cookies before consent");
  await page.getByRole("button", { name: "Accept analytics" }).click();
  await page.waitForResponse((r) => /google-analytics\.com\/g\/collect|analytics\.google\.com\/g\/collect/.test(r.url()), { timeout: 20000 }).catch(() => null);
  assert.ok(google.some((u) => u.includes(`gtag/js?id=${id}`)), "gtag.js loaded after Accept");
  const collects = google.filter((u) => /\/g\/collect/.test(u));
  assert.ok(collects.length >= 1, "a page_view hit was sent after Accept");
  assert.ok(collects.every((u) => u.includes(`tid=${id}`)), "hits go to the configured property");
  assert.ok(collects.every((u) => !/\.pdf|\.png|\/Users\/|C:\\\\/i.test(decodeURIComponent(u))), "no file names or paths in hits");
  const pageViews = collects.filter((u) => /[?&]en=page_view/.test(u)).length;
  assert.equal(pageViews, 1, `exactly one page_view (saw ${pageViews})`);
  ok(`analytics: no hits before Accept; after Accept gtag loads, ${collects.length} hit(s), one page_view, tid ${id}`);
  await page.getByRole("button", { name: "Analytics choice" }).click();
  await page.getByRole("button", { name: "No thanks" }).click();
  await page.waitForTimeout(1200);
  assert.equal((await context.cookies()).filter((c) => /^_ga/.test(c.name)).length, 0, "cookies cleared after withdrawal");
  const after = google.length;
  await page.goto(base + "/features", { waitUntil: "networkidle" });
  assert.equal(google.length, after, "no further hits after withdrawal");
  ok("analytics: withdrawal clears _ga cookies and stops hits");
  await browser.close();
}
console.log(results.map((r) => "PASS " + r).join("\n"));
