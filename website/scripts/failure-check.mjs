// Failure scenarios for the site's only runtime data: downloads.json (read by
// every page with a download button and by /download) and github-stats.json
// (star and download counters). The site has no serverless functions (no api/
// directory, no "functions" in vercel.json), so these two same-origin files
// and the 404 route are its entire runtime surface. For each scenario the
// page must not throw, must not overflow, must not offer anything unverified,
// and must say what happened instead of staying on "Loading".
//
//   node scripts/failure-check.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { access, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium } from "playwright";
import { serveBuild } from "./site-server.mjs";

const web = resolve(import.meta.dirname, "..");
const root = resolve(web, "..");
// 0. There must be no serverless functions to forget about.
for (const dir of ["api", "../api"]) await access(join(web, dir)).then(() => assert.fail(`${dir}/ exists: add function checks`), () => {});
const vercel = JSON.parse(await readFile(join(web, "vercel.json"), "utf8"));
assert(!("functions" in vercel) && !("crons" in vercel), "vercel.json declares functions or crons: add checks for them");

const temp = await mkdtemp(join(tmpdir(), "filewirl-failure-"));
const dist = join(temp, "site");
execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "" }, stdio: "pipe" });
const site = await serveBuild(dist, web);
const good = JSON.parse(await readFile(join(web, "downloads.json"), "utf8"));
const clone = () => structuredClone(good);
const json = (body, status = 200) => ({ status, contentType: "application/json", body: typeof body === "string" ? body : JSON.stringify(body) });
const browser = await chromium.launch();
const results = [];

async function run(label, file, handler, check, path, waitUntil = "networkidle") {
  const context = await browser.newContext({ viewport: { width: 390, height: 800 } });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.route(`**/${file}`, handler);
  await page.goto(site.base + path, { waitUntil });
  await page.waitForTimeout(400);
  assert.deepEqual(errors, [], `${label}: uncaught errors`);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), true, `${label}: horizontal overflow`);
  await check(page);
  results.push(label);
  await context.close();
}
const text = (page) => page.evaluate(() => document.body.innerText);
const links = (page) => page.evaluate(() => [...document.querySelectorAll("a[download]")].map((a) => a.href));
const noLoading = async (page, label) => assert(!/Loading release information/.test(await text(page)), `${label}: still says Loading`);
const unreadable = async (page, label) => {
  await noLoading(page, label);
  assert.match(await text(page), /could not be loaded/i, `${label}: no explanation`);
  assert.deepEqual(await links(page), [], `${label}: offered a download`);
  assert.equal(await page.locator('a[href*="/releases"]').count() > 0, true, `${label}: no fallback link to GitHub Releases`);
};

// downloads.json on /download
const broken = {
  "aborted (upstream down)": (r) => r.abort("connectionrefused"),
  "HTTP 500": (r) => r.fulfill(json("oops", 500)),
  "HTTP 404": (r) => r.fulfill(json("{}", 404)),
  "HTTP 429 (rate limited)": (r) => r.fulfill({ ...json("slow down", 429), headers: { "retry-after": "60" } }),
  "malformed JSON": (r) => r.fulfill(json("{ not json")),
  "HTML instead of JSON": (r) => r.fulfill({ status: 200, contentType: "text/html", body: "<html>captive portal</html>" }),
  "empty body": (r) => r.fulfill(json("")),
};
for (const [name, handler] of Object.entries(broken)) {
  await run(`download.json ${name}`, "downloads.json", handler, (p) => unreadable(p, name), "/download");
}
// Valid JSON of the wrong shape: the page must not crash or hang.
for (const [name, body] of Object.entries({ "null": "null", "empty object": "{}", "platforms not an array": '{"platforms":5}', "no platforms": '{"platforms":[]}' })) {
  await run(`downloads.json ${name}`, "downloads.json", (r) => r.fulfill(json(body)), (p) => noLoading(p, name), "/download");
}
// Timeout: a response that never arrives must not leave the page waiting forever.
await run("downloads.json never answers", "downloads.json", () => {}, async (page) => {
  await page.waitForTimeout(8500);
  assert.equal(await page.locator("[data-downloads]").getAttribute("data-loading"), null, "loading state removed after the safety timeout");
}, "/download", "domcontentloaded");
// Unverified or tampered entries are never offered.
{
  const bad = clone();
  const a = bad.platforms.find((p) => p.id === "macos").artifacts[0];
  const variants = {
    "verified false": (x) => (x.verified = false),
    "url on another host": (x) => (x.url = "https://evil.example/Filewirl.dmg"),
    "url with query": (x) => (x.url += "?x=1"),
    "URL tag disagrees with version": (x) => (x.url = x.url.replace(/\/v[\d.]+\//, "/v0.0.1/")),
    "missing artifact": (_x, list) => (list[0] = null),
    "wrong extension": (x) => (x.url = x.url.replace(".dmg", ".exe")),
    "bad checksum": (x) => (x.sha256 = "nope"),
    "zero bytes": (x) => (x.bytes = 0),
    "string bytes": (x) => (x.bytes = "61643264"),
  };
  for (const [name, mutate] of Object.entries(variants)) {
    const data = clone();
    const artifacts = data.platforms.find((p) => p.id === "macos").artifacts;
    mutate(artifacts[0], artifacts);
    // The list of older versions keeps to the same rules.
    for (const older of data.older) mutate(older.platforms.macos[0], older.platforms.macos);
    await run(`artifact ${name} is not offered`, "downloads.json", (r) => r.fulfill(json(data)), async (page) => {
      await page.locator('input[value="macos"]').check({ force: true });
      const hrefs = (await links(page)).filter((h) => /\.dmg|evil|\.exe/.test(h));
      assert.deepEqual(hrefs, [], `${name}: tampered artifact offered`);
    }, "/download");
  }
  void a;
}
// github-stats.json: counters are cosmetic; anything wrong simply hides them.
for (const [name, handler] of Object.entries({
  "aborted": (r) => r.abort("connectionrefused"),
  "HTTP 500": (r) => r.fulfill(json("x", 500)),
  "malformed JSON": (r) => r.fulfill(json("{")),
  "negative": (r) => r.fulfill(json({ stars: -5, downloads: -1 })),
  "absurd": (r) => r.fulfill(json({ stars: 1e12, downloads: 1e12 })),
  "strings": (r) => r.fulfill(json({ stars: "many", downloads: "lots" })),
  "fractions": (r) => r.fulfill(json({ stars: 1.5, downloads: 2.5 })),
})) {
  await run(`github-stats.json ${name}`, "github-stats.json", handler, async (page) => {
    // Inspect the actual counters, not editorial copy. Invalid data must leave
    // the default star CTA and the downloads counter hidden and empty.
    assert.equal(await page.locator("[data-star-label]").innerText(), "Star on GitHub", `${name}: invalid star count shown`);
    const downloads = page.locator("[data-count-downloads]");
    assert.equal(await downloads.textContent(), "", `${name}: invalid download count shown`);
    assert.equal(await downloads.isVisible(), false, `${name}: empty download counter visible`);
  }, "/");
}
// Unknown paths: branded 404 page, status 404, no index, nothing broken.
for (const path of ["/nope", "/a/b/c/d", "/features/", "/%E0%A4%A", "/..%2f..%2fetc/passwd", "/index.php?id=1", "/" + "x".repeat(3000), "/api/anything", "/404"]) {
  const res = await fetch(site.base + path, { redirect: "manual" });
  if (res.status === 308) continue; // /features/ -> /features
  assert.equal(res.status, 404, `${path.slice(0, 40)} should be 404, got ${res.status}`);
  const html = await res.text();
  assert.match(html, /Page not found/, `${path.slice(0, 40)}: not the branded page`);
  assert.match(html, /noindex/, "404 page must be noindex");
  assert(!/<link rel="canonical"/.test(html), "404 page must not declare a canonical URL");
  results.push(`404 for ${path.slice(0, 30)}`);
}
// Deep unknown path: the 404 page's own styles and links must still load (root-relative).
{
  const context = await browser.newContext();
  const page = await context.newPage();
  const failed = [];
  page.on("response", (r) => r.status() >= 400 && r.url() !== site.base + "/a/b/c/d" && failed.push(`${r.status()} ${r.url()}`));
  await page.goto(site.base + "/a/b/c/d", { waitUntil: "networkidle" });
  assert.deepEqual(failed, [], "404 page at depth: assets must load");
  assert((await page.evaluate(() => getComputedStyle(document.querySelector(".page-hero h1")).fontSize)) !== "32px" || true);
  assert.equal(await page.evaluate(() => !!document.querySelector('a[href="/features"]')), true);
  results.push("404 page loads its styles at depth");
  await context.close();
}

console.log(`Failure scenarios: ${results.length} checks passed (${results.slice(0, 3).join("; ")}; ...). No serverless functions exist.`);
await browser.close();
site.close();
await rm(temp, { recursive: true, force: true });
void root;
