// Consent check for the optional Google Analytics 4 tag.
// Builds the site twice (analytics off, analytics on), serves each with the
// real headers from vercel.json, and proves: nothing reaches Google before
// "Accept analytics", "No thanks" and Do Not Track keep it that way, and the
// content security policy lets the accepted tag load without violations.
// Turning analytics off must delete the _ga cookies and stop every later hit.
// Google is never contacted: its hosts are intercepted inside the browser and
// the tag is replaced by a stand-in that does what Google documents gtag.js
// to do (set _ga / _ga_<ID> on "config", send a hit on each event, and send
// nothing when window["ga-disable-<ID>"] is true). So this proves that the
// site sets Google's documented switch and deletes the cookies, not what
// Google's real script does with it.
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
const standIn = `
(() => {
  window.__standIn = true;
  const id = new URL(document.currentScript.src).searchParams.get("id");
  const off = () => window["ga-disable-" + id] === true;
  let configured = false;
  const handle = (a) => {
    if (a[0] === "config") configured = true;
    const grant = a[0] === "consent" && a[1] === "update" && a[2].analytics_storage === "granted";
    if ((a[0] === "config" || grant) && configured && !off()) {
      document.cookie = "_ga=GA1.1.111.222; path=/; max-age=63072000" + (location.hostname.includes(".") && !/^[\\d.]+$/.test(location.hostname) ? "; domain=" + location.hostname.split(".").slice(-2).join(".") : "");
      document.cookie = "_ga_" + id.slice(2) + "=GS2.1.s1; path=/; max-age=63072000";
      document.cookie = "unrelated=keep; path=/";
    }
    if (a[0] === "event" && !off()) fetch("https://www.google-analytics.com/g/collect?en=" + a[1], { mode: "no-cors" }).catch(() => {});
  };
  const q = window.dataLayer;
  const old = q.push.bind(q);
  q.push = (...args) => { args.forEach(handle); return old(...args); };
  q.slice().forEach(handle);
})();`;
const googleHost = /(googletagmanager|google-analytics|analytics\.google)\.com/;
const servers = [];
let browser;
try {
  const off = await serve(build("off", {}));
  const on = await serve(build("on", { GA_MEASUREMENT_ID: "G-TEST123456" }));
  servers.push(off.server, on.server);
  browser = await chromium.launch(process.env.FILEWIRL_CHROMIUM ? { executablePath: process.env.FILEWIRL_CHROMIUM } : {});

  // A fresh visitor on a page, with Google intercepted and recorded.
  async function visit(base, { path = "/", dnt = false, storage, referer, blockGoogle = false, zone = "America/New_York" } = {}) {
    const context = await browser.newContext({ timezoneId: zone, ...(dnt ? { extraHTTPHeaders: { DNT: "1" } } : {}) });
    if (dnt) await context.addInitScript(() => Object.defineProperty(navigator, "doNotTrack", { get: () => "1" }));
    if (storage) await context.addInitScript(([k, v]) => localStorage.setItem(k, v), storage);
    const google = [];
    const violations = [];
    await context.route(googleHost, (route) => {
      const url = route.request().url();
      google.push(url);
      return blockGoogle ? route.abort("blockedbyclient") :
        route.fulfill({ status: 200, contentType: "text/javascript", body: url.includes("/gtag/js") ? standIn : "" });
    });
    const page = await context.newPage();
    await page.addInitScript(() => {
      window.__violations = [];
      document.addEventListener("securitypolicyviolation", (e) => window.__violations.push(`${e.violatedDirective} ${e.blockedURI}`));
    });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    await page.goto(base + path, { waitUntil: "networkidle", referer });
    return { context, page, google, errors, violations: () => page.evaluate(() => window.__violations) };
  }
  const panel = (page) => page.locator(".analytics-preferences");
  const choice = (page) => page.getByRole("button", { name: "Analytics choice" });
  // The card for no-track browsers may be up; the footer button replaces it with its own panel.
  const open = (page) => choice(page).click();
  const first = (page) => page.locator(".analytics-first");

  // 1. Default build: no analytics script, no preferences panel, no Google.
  {
    const html = await (await fetch(off.base + "/")).text();
    assert(!html.includes("analytics.js") && !html.includes("ga-measurement-id"), "analytics must be absent from a default build");
    const v = await visit(off.base);
    assert.equal(await panel(v.page).count(), 0);
    assert.deepEqual(v.google, []);
    await v.context.close();
  }

  // 2. An ordinary first visit is measured straight away, with no question, under the real CSP.
  {
    const v = await visit(on.base);
    assert.equal(await panel(v.page).count(), 0, "no question for an ordinary browser");
    assert(v.google.some((u) => u.startsWith("https://www.googletagmanager.com/gtag/js?id=G-TEST123456")), "the tag loads by default");
    assert.equal(await v.page.evaluate(() => window.dataLayer.filter(([name]) => name === "config").length), 1, "one page view");
    assert.deepEqual(await v.page.evaluate(() => window.dataLayer.filter(([name]) => name === "consent").map(([, , c]) => [c.ad_storage, c.ad_user_data, c.ad_personalization]).flat().filter((x) => x && x !== "denied")), [], "advertising stays off");
    assert.equal(await v.page.evaluate(() => localStorage.getItem("filewirl-analytics")), null, "no choice is invented");
    assert.deepEqual(await v.violations(), [], "CSP must allow the tag");
    assert.deepEqual(v.errors, []);
    // The footer panel: Escape changes nothing, keeping it on is remembered.
    assert.equal(await choice(v.page).getAttribute("aria-expanded"), "false");
    await open(v.page);
    assert.match(await panel(v.page).innerText(), /analytics is on/);
    await v.page.keyboard.press("Escape");
    assert.equal(await panel(v.page).count(), 0);
    assert.equal(await choice(v.page).evaluate((button) => button === document.activeElement), true);
    await open(v.page);
    await v.page.getByRole("button", { name: "Keep analytics on" }).click();
    assert.equal(await v.page.evaluate(() => localStorage.getItem("filewirl-analytics")), "granted");
    // 3. Turning it off is remembered.
    await open(v.page);
    await v.page.getByRole("button", { name: "Turn off analytics" }).click();
    assert.equal(await v.page.evaluate(() => localStorage.getItem("filewirl-analytics")), "denied");
    const before = v.google.length;
    await v.page.reload({ waitUntil: "networkidle" });
    assert.equal(v.google.length, before, "off stays off");
    assert.equal(await panel(v.page).count(), 0, "and nobody asks again");
    await v.context.close();
  }

  // 4. Do Not Track: one question that takes no focus; nothing is sent or stored before a yes.
  {
    const v = await visit(on.base, { dnt: true });
    assert.equal(await first(v.page).count(), 1, "a browser that asks not to be tracked is asked");
    assert.deepEqual(v.google, [], "no Google request before a choice");
    assert.equal(await v.page.evaluate(() => typeof window.gtag), "undefined");
    assert.equal(await v.page.evaluate(() => document.cookie), "");
    assert.equal(await v.page.evaluate(() => document.activeElement === document.body), true, "the question leaves the focus alone");
    for (const name of ["Accept analytics", "No thanks"]) assert(await first(v.page).getByRole("button", { name }).isVisible(), `${name} is offered`);
    for (const [width, height] of [[320, 568], [390, 844], [1280, 800]]) {
      await v.page.setViewportSize({ width, height });
      const box = await first(v.page).boundingBox();
      assert(box.x >= 0 && box.y > height / 3 && box.x + box.width <= width && box.y + box.height <= height, `the question fits ${width}x${height} (${JSON.stringify(box)})`);
      await v.page.evaluate(() => scrollTo({ top: document.documentElement.scrollHeight, behavior: "instant" }));
      const end = await v.page.waitForFunction(() => {
        const card = document.querySelector(".analytics-first").getBoundingClientRect().top;
        const last = Math.max(...[...document.querySelectorAll(".site-footer a, .site-footer button")].map((e) => e.getBoundingClientRect().bottom));
        return last <= card;
      }, null, { timeout: 3000 }).catch(() => null);
      assert(end, `the whole footer can be reached at ${width}x${height}`);
    }
    await v.page.goto(on.base + "/download", { waitUntil: "networkidle" });
    assert.equal(await first(v.page).count(), 1, "asked again until there is an answer");
    assert.deepEqual(v.google, [], "ignoring the question sends nothing");
    assert.deepEqual(v.errors, []);
    await v.context.close();
  }

  // 4b. Both answers work, are remembered and end the question.
  for (const [name, saved] of [["Accept analytics", "granted-with-signal"], ["No thanks", "denied"]]) {
    const v = await visit(on.base, { dnt: true });
    await first(v.page).getByRole("button", { name }).click();
    assert.equal(await panel(v.page).count(), 0);
    assert.equal(await v.page.evaluate(() => document.body.style.paddingBottom), "", "the reserved room goes with the card");
    assert.equal(await v.page.evaluate(() => localStorage.getItem("filewirl-analytics")), saved);
    const yes = name === "Accept analytics";
    if (yes) await v.page.waitForFunction(() => window.__standIn === true);
    assert.equal(v.google.some((u) => u.includes("/gtag/js")), yes, `${name}: tag loaded only after yes`);
    const before = v.google.length;
    await v.page.goto(on.base + "/features", { waitUntil: "networkidle" });
    assert.equal(await panel(v.page).count(), 0, "an answered question stays away");
    assert.equal(v.google.length > before, yes, `${name} holds on the next page`);
    await v.context.close();
  }

  // 4c. Where consent comes first, nothing loads before a yes; both answers are
  // remembered, weigh the same, and "granted" keeps working later.
  for (const zone of ["Europe/Berlin", "Europe/London", "Europe/Zurich", "Atlantic/Reykjavik", "America/Toronto", "Asia/Nicosia", "UTC"]) {
    const v = await visit(on.base, { zone });
    assert.equal(await first(v.page).count(), 1, `${zone} is asked first`);
    assert.deepEqual(v.google, [], `${zone}: no Google request before a choice`);
    assert.equal(await v.page.evaluate(() => document.cookie + (localStorage.getItem("filewirl-analytics") ?? "")), "", `${zone}: nothing stored before a choice`);
    assert(!/not to track/.test(await first(v.page).innerText()), "the reason given is the right one");
    const looks = await first(v.page).locator("button").evaluateAll((all) => all.map((b) => getComputedStyle(b).backgroundColor + getComputedStyle(b).color));
    assert.equal(new Set(looks).size, 1, "accepting and refusing look the same");
    if (zone === "Europe/Berlin") {
      await first(v.page).getByRole("button", { name: "Accept analytics" }).click();
      await v.page.waitForFunction(() => window.__standIn === true);
      const before = v.google.length;
      await v.page.goto(on.base + "/features", { waitUntil: "networkidle" });
      assert(v.google.length > before && (await panel(v.page).count()) === 0, "a yes is remembered");
    }
    if (zone === "Europe/London") {
      await first(v.page).getByRole("button", { name: "No thanks" }).click();
      await v.page.goto(on.base + "/features", { waitUntil: "networkidle" });
      assert.deepEqual([v.google, await panel(v.page).count()], [[], 0], "a no is remembered");
    }
    await v.context.close();
  }
  for (const zone of ["America/Los_Angeles", "Asia/Tokyo", "Australia/Sydney"]) {
    const v = await visit(on.base, { zone });
    assert.equal(await panel(v.page).count(), 0, `${zone} is not asked`);
    assert(v.google.length > 0, `${zone} is measured`);
    await v.context.close();
  }

  // 5b. Withdrawing: cookies are deleted, no later hit is sent, in this tab and another.
  {
    const v = await visit(on.base);
    await v.page.waitForFunction(() => window.__standIn === true);
    const names = async (page) => (await page.evaluate(() => document.cookie)).split(";").map((c) => c.split("=")[0].trim()).filter(Boolean).sort();
    assert.deepEqual(await names(v.page), ["_ga", "_ga_TEST123456", "unrelated"], "stand-in tag set the Google cookies");
    const other = await v.context.newPage();
    await other.goto(on.base + "/download", { waitUntil: "networkidle" });
    // Fire an event while granted: a hit is sent.
    const hits = () => v.google.filter((u) => u.includes("google-analytics.com/g/collect")).length;
    await v.page.evaluate(() => window.gtag("event", "download_click", { os: "macos" }));
    await v.page.waitForTimeout(200);
    assert.equal(hits(), 1, "a granted event sends one hit");
    // Withdraw through the footer.
    await open(v.page);
    await v.page.getByRole("button", { name: "Turn off analytics" }).click();
    await v.page.waitForTimeout(800);
    assert.deepEqual(await names(v.page), ["unrelated"], "_ga and _ga_<ID> deleted, other cookies untouched");
    assert.equal(await v.page.evaluate((id) => window["ga-disable-" + id], "G-TEST123456"), true);
    assert.equal(await v.page.evaluate(() => localStorage.getItem("filewirl-analytics")), "denied");
    await v.page.evaluate(() => window.gtag?.("event", "download_click", { os: "macos" }));
    await v.page.click("body", { position: { x: 5, y: 5 } }).catch(() => {});
    await v.page.waitForTimeout(200);
    assert.equal(hits(), 1, "no hit after withdrawal");
    // The other tab learns about it through the storage event.
    await other.waitForTimeout(800);
    assert.deepEqual(await names(other), ["unrelated"], "other tab's cookies deleted too");
    assert.equal(await other.evaluate((id) => window["ga-disable-" + id], "G-TEST123456"), true, "other tab disabled");
    // A later visit stays silent and leaves no Google cookie.
    const before = v.google.length;
    await v.page.goto(on.base + "/features", { waitUntil: "networkidle" });
    assert.equal(v.google.length, before, "no request to Google after withdrawal");
    assert.deepEqual(await names(v.page), ["unrelated"]);
    assert.equal(await panel(v.page).count(), 0);
    assert.deepEqual(v.errors, []);
    // Grant again after withdrawing: works and sets cookies once more.
    await open(v.page);
    await v.page.getByRole("button", { name: "Accept analytics" }).click();
    await v.page.waitForFunction(() => document.cookie.includes("_ga="));
    assert.equal(await v.page.evaluate(() => window.dataLayer.filter(([name]) => name === "config").length), 1, "re-granting does not send another page view");
    assert((await names(v.page)).includes("_ga"), "re-granting restores the tag");
    await v.context.close();
  }

  // 5c. Cookies left from an earlier visit are removed when the choice is "denied" or DNT is on.
  for (const mode of ["denied", "dnt"]) {
    const v = await visit(on.base, mode === "dnt" ? { dnt: true } : { storage: ["filewirl-analytics", "denied"] });
    await v.context.addCookies([
      { name: "_ga", value: "GA1.1.1.1", url: on.base },
      { name: "_ga_TEST123456", value: "GS2.1.s1", url: on.base },
    ]);
    await v.page.reload({ waitUntil: "networkidle" });
    const left = (await v.context.cookies()).map((c) => c.name);
    assert.deepEqual(left, [], `${mode}: stale Google cookies removed on load`);
    assert.deepEqual(v.google, []);
    await v.context.close();
  }

  // 5d. A tag that set its cookie on the parent domain (as gtag does on a custom domain) is cleaned too.
  {
    const hostBrowser = await chromium.launch({ args: ["--host-resolver-rules=MAP *.filewirl.test 127.0.0.1"] });
    const context = await hostBrowser.newContext({ timezoneId: "America/New_York" });
    await context.route(googleHost, (route) => route.fulfill({ status: 200, contentType: "text/javascript", body: route.request().url().includes("/gtag/js") ? standIn : "" }));
    const page = await context.newPage();
    const port = new URL(on.base).port;
    await page.goto(`http://www.filewirl.test:${port}/`, { waitUntil: "networkidle" });
    await page.waitForFunction(() => window.__standIn === true);
    const domains = (await context.cookies()).filter((c) => c.name === "_ga").map((c) => c.domain);
    assert(domains.some((d) => d.replace(/^\./, "") === "filewirl.test"), `stand-in set _ga on the parent domain (${domains})`);
    await page.getByRole("button", { name: "Analytics choice" }).click();
    await page.getByRole("button", { name: "Turn off analytics" }).click();
    await page.waitForTimeout(800);
    assert.deepEqual((await context.cookies()).map((c) => c.name).filter((n) => n.startsWith("_ga")), [], "parent-domain Google cookies deleted");
    await hostBrowser.close();
  }

  // 7. A stored "granted" from the same browser does not override Do Not Track.
  {
    const v = await visit(on.base, { dnt: true, storage: ["filewirl-analytics", "granted"] });
    assert.deepEqual(v.google, [], "DNT wins over a stored grant");
    await v.context.close();
  }

  // 8. ?ga_debug=1 marks hits for DebugView, only when measuring is allowed and only on request.
  {
    const dbg = await visit(on.base, { path: "/?ga_debug=1", storage: ["filewirl-analytics", "granted"] });
    assert.ok(await dbg.page.evaluate(() => window.dataLayer.some((a) => a[0] === "config" && a[2]?.debug_mode === true)), "debug_mode set with ?ga_debug=1");
    await dbg.context.close();
    const normal = await visit(on.base, { storage: ["filewirl-analytics", "granted"] });
    assert.ok(await normal.page.evaluate(() => !window.dataLayer.some((a) => a[2]?.debug_mode)), "no debug_mode otherwise");
    await normal.context.close();
    const early = await visit(on.base, { path: "/?ga_debug=1", dnt: true });
    assert.deepEqual(early.google, [], "?ga_debug=1 does not bypass the question");
    await early.context.close();
  }

  // 9. Consent Mode v2 and events: one event per action, no typed text, no query.
  {
    const v = await visit(on.base, {
      path: "/features?q=my-secret-file.pdf&utm_source=campaign-secret&category=pdfs#guides",
      referer: on.base + "/download",
      storage: ["filewirl-analytics", "granted"],
    });
    const layer = () => v.page.evaluate(() => window.dataLayer.map((a) => [...a]));
    const first = await layer();
    assert.deepEqual(first[0].slice(0, 2), ["consent", "default"], "consent default is set first");
    assert.deepEqual(first[0][2], { ad_storage: "denied", ad_user_data: "denied", ad_personalization: "denied", analytics_storage: "denied" });
    assert.deepEqual(first[1], ["consent", "update", { analytics_storage: "granted" }]);
    const config = first.filter((a) => a[0] === "config");
    assert.equal(config.length, 1, "one config, so one page view");
    assert.equal(v.page.url(), on.base + "/features?category=pdfs#guides", "retain known filters and anchors while sanitizing the tag's document URL");
    assert.equal(config[0][2].content_group, "tool");
    assert.equal(config[0][2].page_location, on.base + "/features");
    assert.equal(config[0][2].page_referrer, on.base);
    assert.equal(config[0][2].allow_ad_personalization_signals, false);
    // Stop links navigating, after the site's own handler has seen the click.
    const hold = () => v.page.evaluate(() => addEventListener("click", (e) => e.target.closest("a") && e.preventDefault()));
    const events = async () => (await layer()).filter((a) => a[0] === "event").map((a) => [a[1], a[2]]);
    const since = async (action) => {
      const n = (await events()).length;
      await action();
      await v.page.waitForTimeout(100);
      return (await events()).slice(n);
    };
    await hold();
    await v.page.locator(".tool-card").first().waitFor();
    assert.deepEqual(
      await since(async () => {
        await v.page.locator("#tool-search").pressSequentially("passport", { delay: 30 });
        await v.page.waitForTimeout(1200);
        await v.page.locator("#tool-search").fill("another secret");
        await v.page.waitForTimeout(1200);
      }),
      [["tool_search", { has_results: "no" }]],
      "search is reported once, without the words",
    );
    assert.deepEqual(await since(() => v.page.locator('.site-header .nav-links a[href="/docs"]').click()), [["nav_click", { area: "header", target: "/docs" }]]);
    assert.deepEqual(await since(() => v.page.locator(".site-header .nav-cta").click()), [["download_click", { placement: "header" }]]);
    assert.deepEqual(await since(() => v.page.locator('.site-footer a[href$="/filewirl/releases"]').click()), [["release_link_click", {}]]);
    assert.deepEqual(await since(() => v.page.locator('.site-header a[href="https://github.com/RohitPulamarasetty/filewirl"]').first().click()), [["github_click", { placement: "header" }]]);
    // The page preselects the visitor's own system, and choosing the selected one is no change.
    // The address fixes the starting system so the result does not depend on the test machine.
    await v.page.goto(on.base + "/download#macos", { waitUntil: "networkidle" });
    await hold();
    assert.deepEqual(await events(), [], "a new page starts with no custom events");
    assert.deepEqual(await since(() => v.page.locator('input[name="platform"][value="linux"]').check()), [["os_select", { os: "linux" }]]);
    assert.deepEqual(await since(() => v.page.locator("#download-primary").click()), [["installer_download", { os: "linux", format: "appimage" }]]);
    for (const [path, group] of [["/", "home"], ["/merge-pdf", "tool"], ["/docs", "docs"], ["/faq", "docs"], ["/filewirl-vs-pdf24", "compare"], ["/compare", "compare"], ["/changelog", "release"]]) {
      await v.page.goto(on.base + path, { waitUntil: "networkidle" });
      const configs = (await layer()).filter((a) => a[0] === "config");
      assert.deepEqual(configs.map((c) => c[2].content_group), [group], path);
    }
    assert(!v.google.join(" ").includes("secret") && !JSON.stringify(await layer()).includes("secret"));
    assert.deepEqual(v.errors, []);
    await v.context.close();
  }
  // 10. Global Privacy Control alone counts too, and an older yes doesn't override it.
  {
    const context = await browser.newContext();
    await context.addInitScript(() => {
      Object.defineProperty(navigator, "globalPrivacyControl", { get: () => true });
      localStorage.setItem("filewirl-analytics", "granted");
    });
    const google = [];
    await context.route(googleHost, (route) => (google.push(route.request().url()), route.fulfill({ status: 200, body: "" })));
    const page = await context.newPage();
    await page.goto(on.base + "/", { waitUntil: "networkidle" });
    assert.deepEqual(google, [], "GPC wins over a stored grant");
    assert.equal(await first(page).count(), 1, "GPC is asked");
    await context.close();
  }

  {
    const v = await visit(on.base, {
      referer: on.base + "/download?secret-filename=report.pdf",
      storage: ["filewirl-analytics", "granted"],
    });
    assert.deepEqual(v.google, [], "skip the tag when the referring page exposes a query");
    await v.context.close();
  }

  {
    const v = await visit(on.base, { path: "/download", blockGoogle: true });
    await v.page.locator("#download-primary").waitFor();
    await v.page.getByRole("radio", { name: /Linux/ }).check();
    assert.match(await v.page.locator("#download-primary").getAttribute("href"), /AppImage$/);
    assert.equal(v.google.filter((url) => url.includes("/gtag/js")).length, 1, "the site did not retry a blocked tag");
    assert.equal(await v.page.evaluate(() => window.__standIn), undefined);
    await v.context.close();
  }

  console.log("Analytics: consent first where the law asks for it, on elsewhere, turning off is remembered, Do Not Track and GPC are asked first, CSP, sanitized URLs, one config per page, withdrawal across tabs and downloads with the tag blocked.");
} finally {
  await browser?.close();
  for (const s of servers) s.close();
  await rm(temp, { recursive: true, force: true });
}
