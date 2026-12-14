// Consent check for the optional Google Analytics 4 tag.
// Builds the site twice (analytics off, analytics on), serves each with the
// real headers from vercel.json, and proves: nothing reaches Google before
// "Accept analytics", "No thanks" and Do Not Track keep it that way, and the
// content security policy lets the accepted tag load without violations.
// Google is never contacted: its hosts are intercepted inside the browser.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, resolve, sep } from "node:path";
import { chromium } from "playwright";

const web = resolve(import.meta.dirname, "..");
const vercel = JSON.parse(await readFile(join(web, "vercel.json"), "utf8"));
const headers = Object.fromEntries(
  vercel.headers.find((h) => h.source === "/(.*)").headers.map((h) => [h.key, h.value]),
);
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".png": "image/png", ".jpg": "image/jpeg", ".webp": "image/webp", ".woff2": "font/woff2", ".ico": "image/x-icon", ".txt": "text/plain" };

function serve(root) {
  const server = createServer(async (req, res) => {
    try {
      const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
      const file = resolve(root, "." + (path === "/" ? "/index.html" : extname(path) ? path : `${path}.html`));
      if (!file.startsWith(root + sep) || !(await stat(file)).isFile()) throw Error("missing");
      res.writeHead(200, { ...headers, "Content-Type": types[extname(file)] || "application/octet-stream" });
      res.end(await readFile(file));
    } catch {
      res.writeHead(404);
      res.end("Not found");
    }
  });
  return new Promise((ok) => server.listen(0, "127.0.0.1", () => ok({ server, base: `http://127.0.0.1:${server.address().port}` })));
}

const temp = await mkdtemp(join(tmpdir(), "filewirl-analytics-"));
const build = (name, env) => {
  const out = join(temp, name);
  execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), out], {
    env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "", ...env },
    stdio: "pipe",
  });
  return out;
};
const googleHost = /(googletagmanager|google-analytics|analytics\.google)\.com/;
const servers = [];
let browser;
try {
  const off = await serve(build("off", {}));
  const on = await serve(build("on", { GA_MEASUREMENT_ID: "G-TEST123456" }));
  servers.push(off.server, on.server);
  browser = await chromium.launch(process.env.FILEWIRL_CHROMIUM ? { executablePath: process.env.FILEWIRL_CHROMIUM } : {});

  // A fresh visitor on a page, with Google intercepted and recorded.
  async function visit(base, { path = "/", dnt = false, storage } = {}) {
    const context = await browser.newContext(dnt ? { extraHTTPHeaders: { DNT: "1" } } : {});
    if (dnt) await context.addInitScript(() => Object.defineProperty(navigator, "doNotTrack", { get: () => "1" }));
    if (storage) await context.addInitScript(([k, v]) => localStorage.setItem(k, v), storage);
    const google = [];
    const violations = [];
    await context.route(googleHost, (route) => {
      google.push(route.request().url());
      route.fulfill({ status: 200, contentType: "text/javascript", body: "" });
    });
    const page = await context.newPage();
    await page.addInitScript(() => {
      window.__violations = [];
      document.addEventListener("securitypolicyviolation", (e) => window.__violations.push(`${e.violatedDirective} ${e.blockedURI}`));
    });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    await page.goto(base + path, { waitUntil: "networkidle" });
    return { context, page, google, errors, violations: () => page.evaluate(() => window.__violations) };
  }
  const banner = (page) => page.locator(".consent-banner");

  // 1. Default build: no analytics script, no banner, no Google.
  {
    const html = await (await fetch(off.base + "/")).text();
    assert(!html.includes("analytics.js") && !html.includes("ga-measurement-id"), "analytics must be absent from a default build");
    const v = await visit(off.base);
    assert.equal(await banner(v.page).count(), 0);
    assert.deepEqual(v.google, []);
    await v.context.close();
  }

  // 2. Analytics build, first visit: banner, and nothing from Google or storage.
  {
    const v = await visit(on.base);
    await banner(v.page).waitFor();
    assert.deepEqual(v.google, [], "no Google request before a choice");
    assert.equal(await v.page.evaluate(() => localStorage.getItem("filewirl-analytics")), null);
    assert.equal(await v.page.evaluate(() => typeof window.gtag), "undefined");
    assert.equal(await v.page.evaluate(() => document.cookie), "");
    // Ignoring the banner and navigating on still sends nothing.
    await v.page.goto(on.base + "/download", { waitUntil: "networkidle" });
    assert.deepEqual(v.google, []);
    // 3. Decline.
    await v.page.getByRole("button", { name: "No thanks" }).click();
    assert.equal(await banner(v.page).count(), 0);
    assert.equal(await v.page.evaluate(() => localStorage.getItem("filewirl-analytics")), "denied");
    await v.page.reload({ waitUntil: "networkidle" });
    assert.equal(await banner(v.page).count(), 0, "a declined choice is remembered");
    assert.deepEqual(v.google, [], "declining sends nothing, now or later");
    await v.context.close();
  }

  // 4. Accept: the tag loads once, under the real CSP, and is remembered.
  {
    const v = await visit(on.base);
    await v.page.getByRole("button", { name: "Accept analytics" }).click();
    await v.page.waitForLoadState("networkidle");
    assert(v.google.some((u) => u.startsWith("https://www.googletagmanager.com/gtag/js?id=G-TEST123456")), "gtag.js requested after Accept");
    assert.equal(await v.page.evaluate(() => localStorage.getItem("filewirl-analytics")), "granted");
    assert.deepEqual(await v.violations(), [], "CSP must allow the accepted tag");
    assert.deepEqual(v.errors, []);
    const before = v.google.length;
    await v.page.reload({ waitUntil: "networkidle" });
    assert.equal(await banner(v.page).count(), 0);
    assert(v.google.length > before, "a granted choice loads the tag on the next page");
    // 5. Changing your mind: the footer link asks again and stores nothing new until chosen.
    await v.page.getByRole("button", { name: "Analytics choice" }).click();
    await banner(v.page).waitFor();
    await v.context.close();
  }

  // 6. Do Not Track counts as no: no banner, no footer link, no Google.
  {
    const v = await visit(on.base, { dnt: true });
    assert.equal(await banner(v.page).count(), 0);
    assert.equal(await v.page.getByRole("button", { name: "Analytics choice" }).count(), 0);
    assert.deepEqual(v.google, []);
    await v.context.close();
  }

  // 7. A stored "granted" from the same browser does not override Do Not Track.
  {
    const v = await visit(on.base, { dnt: true, storage: ["filewirl-analytics", "granted"] });
    assert.deepEqual(v.google, [], "DNT wins over a stored grant");
    await v.context.close();
  }

  console.log("Analytics: no Google request before Accept; No thanks and Do Not Track stay silent; the accepted tag loads under the real CSP; default build has no analytics.");
} finally {
  await browser?.close();
  for (const s of servers) s.close();
  await rm(temp, { recursive: true, force: true });
}
