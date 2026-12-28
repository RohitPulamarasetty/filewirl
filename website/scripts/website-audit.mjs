// Cross-browser layout, link and accessibility-behaviour audit of the built site.
//
//   node scripts/website-audit.mjs                      # all browsers, all widths
//   BROWSERS=webkit WIDTHS=320,390 node scripts/website-audit.mjs
//   AUDIT_OUT=/some/dir  keeps results.json there
//   PART=1/4             every fourth page, so four runs can share the work
//   AUDIT_EXTERNAL=1     also sends HEAD requests to external links (needs network)
//
// Builds the site into a temporary directory (production settings), serves it
// like the real hosting (scripts/site-server.mjs) and, for every page, browser
// and width, checks: horizontal overflow, text that is clipped or overlaps
// other text, console errors and warnings, page errors, failed or 4xx/5xx
// requests, CSP violations, images without alt, internal links and anchors.
// At two widths per browser it also tabs through each page (focus order and a
// visible focus indicator) and loads each page with prefers-reduced-motion.
// Exits 1 when any check fails.
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium, firefox, webkit } from "playwright";
import { serveBuild } from "./site-server.mjs";

const web = resolve(import.meta.dirname, "..");
const engines = { chromium, firefox, webkit };
const browsers = (process.env.BROWSERS || "chromium,firefox,webkit").split(",");
const theme = process.env.THEME || "light";
const widths = (process.env.WIDTHS || "320,360,390,768,1024,1280,1440,1920").split(",").map(Number);
const heightFor = (w) => (w < 700 ? 800 : 900);
const temp = await mkdtemp(join(tmpdir(), "filewirl-audit-"));
const out = process.env.AUDIT_OUT ? resolve(process.env.AUDIT_OUT) : temp;
await mkdir(out, { recursive: true });
const dist = join(temp, "site");
execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "" }, stdio: "pipe" });
const sitemap = await readFile(join(dist, "sitemap.xml"), "utf8");
const paths = [...sitemap.matchAll(/<loc>https?:\/\/[^/]+(\/[^<]*)<\/loc>/g)].map((m) => m[1]);
const [part, parts] = (process.env.PART ?? "1/1").split("/").map(Number);
const visited = ["/", ...paths.filter((p) => p !== "/"), "/this-page-does-not-exist"].filter((_, i) => i % parts === part - 1);
const site = await serveBuild(dist, web);
const origin = site.base;

const issues = [];
const note = (browser, width, path, kind, detail) => issues.push({ browser, width, path, kind, detail });
const stats = { loads: 0, tabStops: 0, reducedLoads: 0 };
const ids = new Map(); // path -> Set of element ids
const internalLinks = new Map(); // "path#hash" -> Set of source paths
const externalLinks = new Map();

// Evaluated in the page: layout problems visible right now.
const layoutProbe = () => {
  const vw = document.documentElement.clientWidth;
  const problems = [];
  const root = document.documentElement;
  if (root.scrollWidth > vw + 0) problems.push(`horizontal overflow: scrollWidth ${root.scrollWidth} > ${vw}`);
  if (document.body.scrollWidth > vw + 0) problems.push(`body overflow: ${document.body.scrollWidth} > ${vw}`);
  const describe = (el) => `${el.tagName.toLowerCase()}${el.id ? "#" + el.id : ""}${el.className && typeof el.className === "string" ? "." + el.className.trim().split(/\s+/).slice(0, 2).join(".") : ""} "${(el.textContent || "").trim().replace(/\s+/g, " ").slice(0, 40)}"`;
  const visible = (el) => {
    for (let n = el; n && n.nodeType === 1; n = n.parentElement) {
      const s = getComputedStyle(n);
      if (s.display === "none" || s.visibility === "hidden" || +s.opacity < 0.05) return false;
      const box = n.getBoundingClientRect();
      if (n.matches(".visually-hidden, .sr-only") || (box.width <= 2 && box.height <= 2 && s.overflow !== "visible")) return false; // visually hidden text for screen readers
      if (n.hasAttribute("hidden") || n.getAttribute("aria-hidden") === "true" || n.inert) return false;
      // Content of a closed <details> is not rendered (only its summary is).
      if (n.tagName === "DETAILS" && !n.open && el !== n && !el.closest("details > summary")) return false;
    }
    return true;
  };
  const scrollParent = (el) => {
    for (let n = el; n && n !== document.body; n = n.parentElement) {
      const s = getComputedStyle(n);
      if (/(auto|scroll)/.test(s.overflowX)) return n;
    }
    return null;
  };
  // Text nodes: collect their rectangles.
  const texts = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node; (node = walker.nextNode()); ) {
    if (!/\S/.test(node.nodeValue)) continue;
    const el = node.parentElement;
    if (!el || /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE)$/.test(el.tagName) || !visible(el)) continue;
    // The skip link waits above the viewport until it is focused.
    if (el.closest(".skip-link") && !el.closest(".skip-link").matches(":focus")) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    // Only the painted part counts: cut each rectangle to every scrolling or clipping ancestor.
    const clips = [];
    for (let n = el; n && n !== document.body; n = n.parentElement) {
      const st = getComputedStyle(n);
      if (/(auto|scroll|hidden|clip)/.test(st.overflowX + st.overflowY)) clips.push([n, /(auto|scroll)/.test(st.overflowX + st.overflowY)]);
    }
    const rects = [...range.getClientRects()]
      .map((r) => {
        let { left, right, top, bottom } = r;
        // Scrolling ancestors cut what is outside them; clipped-text problems are reported separately.
        for (const [n, scrolls] of clips) {
          if (!scrolls) continue;
          const b = n.getBoundingClientRect();
          left = Math.max(left, b.left); right = Math.min(right, b.right); top = Math.max(top, b.top); bottom = Math.min(bottom, b.bottom);
        }
        return { left, right, top, bottom, width: right - left, height: bottom - top };
      })
      .filter((r) => r.width > 1 && r.height > 1);
    if (!rects.length) continue;
    texts.push({ el, rects });
  }
  // Text outside the viewport horizontally (not inside a deliberate scroller).
  for (const { el, rects } of texts) {
    if (scrollParent(el) || el.closest(".ticker")) continue;
    if (getComputedStyle(el).position === "fixed" && false) continue;
    for (const r of rects) {
      if (r.right > vw + 1 || r.left < -1) {
        problems.push(`text outside viewport (${Math.round(r.left)}..${Math.round(r.right)} of ${vw}): ${describe(el)}`);
        break;
      }
    }
  }
  // Clipped text: a line of text that extends beyond an ancestor that hides its overflow.
  const clipSeen = new Set();
  for (const { el, rects } of texts) {
    if (el.closest(".ticker")) continue; // decorative format marquee, checked separately
    for (let n = el; n && n !== document.body; n = n.parentElement) {
      const s = getComputedStyle(n);
      const hidesX = /(hidden|clip)/.test(s.overflowX);
      const hidesY = /(hidden|clip)/.test(s.overflowY);
      if (!hidesX && !hidesY) continue;
      const box = n.getBoundingClientRect();
      for (const r of rects) {
        const cutX = hidesX && (r.right > box.right + 1.5 || r.left < box.left - 1.5);
        const cutY = hidesY && (r.bottom > box.bottom + 1.5 || r.top < box.top - 1.5);
        if (cutX || cutY) {
          const key = describe(el);
          if (!clipSeen.has(key)) {
            clipSeen.add(key);
            problems.push(`text clipped by ${describe(n).slice(0, 50)}${cutX ? " (horizontally)" : " (vertically)"}: ${describe(el)}`);
          }
          break;
        }
      }
    }
  }
  // Overlap: two different elements whose text rectangles intersect.
  const flat = [];
  texts.forEach((t, i) => t.rects.forEach((r) => flat.push({ i, r, el: t.el })));
  flat.sort((a, b) => a.r.top - b.r.top);
  const seen = new Set();
  for (let a = 0; a < flat.length; a++) {
    for (let b = a + 1; b < flat.length && flat[b].r.top < flat[a].r.bottom - 2; b++) {
      const A = flat[a], B = flat[b];
      if (A.i === B.i || A.el === B.el || A.el.contains(B.el) || B.el.contains(A.el)) continue;
      const w = Math.min(A.r.right, B.r.right) - Math.max(A.r.left, B.r.left);
      const h = Math.min(A.r.bottom, B.r.bottom) - Math.max(A.r.top, B.r.top);
      if (w > 3 && h > 5) {
        // Ignore text that is not painted on top of the other (a covered, scrolled or masked layer).
        const key = describe(A.el) + " || " + describe(B.el);
        if (!seen.has(key)) {
          seen.add(key);
          problems.push(`text overlaps (${Math.round(w)}x${Math.round(h)} px): ${describe(A.el)} <-> ${describe(B.el)}`);
        }
      }
    }
  }
  // Images and form controls.
  for (const img of document.images) {
    if (!img.hasAttribute("alt")) problems.push(`image without alt: ${img.getAttribute("src")}`);
    else if (img.alt.trim() === "" && (img.getAttribute("src") || img.getAttribute("srcset")) && !(img.getAttribute("role") === "presentation" || img.classList.contains("brand-icon") || img.closest("a,button") || img.closest('[aria-hidden="true"]') || img.closest("[data-decorative]"))) problems.push(`empty alt on content image: ${img.getAttribute("src")}`);
    if (img.complete && img.currentSrc && img.naturalWidth === 0 && img.offsetParent !== null) problems.push(`broken image: ${img.currentSrc}`);
  }
  for (const m of document.querySelectorAll("object[data], video, audio, iframe")) problems.push(`unexpected embedded media: ${m.tagName}`);
  return problems;
};

// Evaluated in the page: tab through the document.
async function tabThrough(page, browserName) {
  const problems = [];
  await page.addStyleTag({ content: "html{scroll-behavior:auto!important}" });
  await page.evaluate(() => { window.scrollTo(0, 0); document.activeElement?.blur(); });
  let last = null;
  const seenSet = new Set();
  let first = null;
  for (let i = 0; i < 160; i++) {
    // WebKit on macOS only tabs to links with Option+Tab (the Safari default); the others use Tab.
    await page.keyboard.press(browserName === "webkit" && process.platform === "darwin" ? "Alt+Tab" : "Tab");
    const info = await page.evaluate(() => {
      const el = document.activeElement;
      if (!el || el === document.body || el === document.documentElement) return { body: true };
      const r = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      const outlineW = parseFloat(s.outlineWidth) || 0;
      const ring = (n) => { const t = getComputedStyle(n); return (t.outlineStyle !== "none" && parseFloat(t.outlineWidth) > 0) || (t.boxShadow && t.boxShadow !== "none"); };
      // A control whose wrapper shows the ring (search field, radio tiles) counts.
      const wrapped = /^(INPUT)$/.test(el.tagName) && [el.parentElement, el.parentElement?.parentElement].some((n) => n && (n.matches(":focus-within") && ring(n)));
      const indicator = wrapped || (s.outlineStyle !== "none" && outlineW > 0 && s.outlineColor !== "rgba(0, 0, 0, 0)") || (s.boxShadow && s.boxShadow !== "none");
      let hidden = false;
      for (let n = el; n; n = n.parentElement) {
        const st = getComputedStyle(n);
        if (st.display === "none" || st.visibility === "hidden") hidden = true;
      }
      const label = (el.getAttribute("aria-label") || el.textContent || el.getAttribute("href") || el.id || "").trim().replace(/\s+/g, " ").slice(0, 40);
      window.__order = window.__order || [];
      const prev = window.__prevFocus;
      let backwards = false;
      if (prev && prev !== el && prev.isConnected) backwards = !!(prev.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_PRECEDING) && !prev.contains(el) && !el.contains(prev);
      window.__prevFocus = el;
      return {
        id: `${el.tagName.toLowerCase()}|${el.getAttribute("href") || el.id || label}|${Math.round(r.top + scrollY)}`,
        label: `${el.tagName.toLowerCase()} "${label}"`,
        indicator: !!indicator,
        zero: r.width < 1 || r.height < 1,
        hidden,
        offscreen: r.right < 0 || r.left > innerWidth || (r.width > 0 && r.bottom < 0) || r.top > innerHeight,
        backwards,
        tabindex: el.getAttribute("tabindex"),
      };
    });
    if (info.body) {
      if (i > 0 && seenSet.size) break; // focus left the page (to the browser UI): one full cycle
      continue;
    }
    if (seenSet.has(info.id)) break;
    seenSet.add(info.id);
    first ??= info.label;
    stats.tabStops++;
    if (!info.indicator) problems.push(`no focus indicator on ${info.label}`);
    if (info.zero || info.hidden) problems.push(`focus lands on invisible element ${info.label}`);
    // WebKit may scroll a moment after it moves the focus. One that never comes into view is the fault.
    if (info.offscreen && !info.zero) info.offscreen = await page.waitForFunction(() => {
      const r = document.activeElement.getBoundingClientRect();
      return r.right >= 0 && r.left <= innerWidth && r.bottom >= 0 && r.top <= innerHeight;
    }, null, { timeout: 1500 }).then(() => false, () => true);
    if (info.offscreen && !info.zero) problems.push(`focused element not scrolled into view: ${info.label}`);
    if (info.backwards) problems.push(`focus order goes backwards in the document at ${info.label}`);
    if (info.tabindex && +info.tabindex > 0) problems.push(`positive tabindex on ${info.label}`);
    last = info.label;
  }
  if (!seenSet.size) problems.push("no element could be reached with Tab");
  else if (!/skip/i.test(first || "")) problems.push(`first tab stop is ${first}, expected the skip link`);
  return problems;
}

try {
  for (const name of browsers) {
    const browser = await engines[name].launch();
    console.log(`\n== ${name} ${browser.version()}`);
    for (const width of widths) {
      const context = await browser.newContext({ viewport: { width, height: heightFor(width) }, reducedMotion: "no-preference", colorScheme: theme });
      for (const path of visited) {
        const is404 = path === "/this-page-does-not-exist";
        const page = await context.newPage();
        const messages = [];
        page.on("console", (m) => ["error", "warning"].includes(m.type()) && !(is404 && /status of 404/.test(m.text())) && messages.push(`console ${m.type()}: ${m.text()}`));
        page.on("pageerror", (e) => messages.push(`page error: ${e.message}`));
        page.on("requestfailed", (r) => messages.push(`request failed: ${r.url()} ${r.failure()?.errorText}`));
        page.on("response", (r) => {
          if (r.status() >= 400 && !(is404 && r.url() === origin + path)) messages.push(`HTTP ${r.status()}: ${r.url()}`);
        });
        await page.addInitScript(() => {
          window.__violations = [];
          document.addEventListener("securitypolicyviolation", (e) => window.__violations.push(`${e.violatedDirective} ${e.blockedURI}`));
        });
        const response = await page.goto(origin + path, { waitUntil: "networkidle" });
        stats.loads++;
        // AUDIT_SELFTEST=1 injects known defects so the probes can be shown to catch them.
        if (process.env.AUDIT_SELFTEST && path === "/privacy")
          await page.evaluate(() => {
            document.querySelector("main").insertAdjacentHTML("beforeend", `<div id="st" style="position:relative;height:60px"><p style="position:absolute;top:0;left:0;margin:0">Overlap one overlap one</p><p style="position:absolute;top:8px;left:10px;margin:0">Overlap two overlap two</p></div><div style="width:120px;height:20px;overflow:hidden;white-space:nowrap">This text is clipped by its box</div><div style="width:2000px;height:5px;background:red"></div><img src="assets/filewirl-96.png" width="10" height="10"><a href="/no-such-page">dead</a><a href="#no-such-id">dead anchor</a><button style="outline:none;box-shadow:none">no ring</button><a href="/privacy" style="outline:none">no ring link</a>`);
            console.error("selftest console error");
          });
        if (is404) {
          if (response.status() !== 404) note(name, width, path, "status", `unknown path answered ${response.status()}, expected 404`);
          const title = await page.title();
          if (!/not found/i.test(title)) note(name, width, path, "404", `title is "${title}"`);
        } else if (response.status() !== 200) note(name, width, path, "status", `HTTP ${response.status()}`);
        // Trigger scroll reveals and lazy content, then come back.
        // Measure at rest: the site scrolls smoothly, which would leave content mid-flight.
        await page.addStyleTag({ content: "html{scroll-behavior:auto!important}" });
        const height = await page.evaluate(() => document.documentElement.scrollHeight);
        for (let y = 0; y < height; y += 500) {
          await page.evaluate((top) => window.scrollTo(0, top), y);
          await page.waitForTimeout(12);
        }
        await page.evaluate(() => window.scrollTo(0, 0));
        await page.waitForTimeout(250);
        for (const p of await page.evaluate(layoutProbe)) note(name, width, path, "layout", p);
        for (const m of messages) note(name, width, path, "network/console", m);
        for (const v of await page.evaluate(() => window.__violations)) note(name, width, path, "csp", v);
        if (!is404) {
          const info = await page.evaluate(() => ({
            ids: [...document.querySelectorAll("[id]")].map((e) => e.id),
            links: [...document.querySelectorAll("a[href]")].map((a) => a.href),
            lang: document.documentElement.lang,
            h1: document.querySelectorAll("h1").length,
            title: document.title,
            canonical: document.querySelector('link[rel="canonical"]')?.href,
          }));
          ids.set(path, new Set(info.ids));
          if (width === widths[0] || width === widths.at(-1) || true) {
            for (const href of info.links) {
              const u = new URL(href);
              if (u.origin === origin) {
                const key = u.pathname + u.hash;
                if (!internalLinks.has(key)) internalLinks.set(key, new Set());
                internalLinks.get(key).add(path);
              } else if (!externalLinks.has(href)) externalLinks.set(href, path);
            }
          }
          if (!info.lang) note(name, width, path, "meta", "missing lang");
          if (info.h1 !== 1) note(name, width, path, "meta", `${info.h1} h1 elements`);
        }
        // Keyboard and reduced motion at the narrowest and a desktop width.
        if (width === widths[0] || width === 1280) {
          for (const p of await tabThrough(page, name)) note(name, width, path, "keyboard", p);
        }
        await page.close();
      }
      // Reduced motion: every page, once per browser at 390 and 1280.
      if (width === 390 || width === 1280) {
        const rm = await browser.newContext({ viewport: { width, height: heightFor(width) }, reducedMotion: "reduce", colorScheme: theme });
        for (const path of visited) {
          const page = await rm.newPage();
          // This check measures computed motion after the document and font load,
          // not background request idleness (WebKit occasionally never emits it).
          await page.goto(origin + path, { waitUntil: "load", timeout: 60_000 });
          await page.evaluate(() => document.fonts.ready);
          const height = await page.evaluate(() => document.documentElement.scrollHeight);
          for (let y = 0; y < height; y += 600) await page.evaluate((top) => window.scrollTo(0, top), y);
          await page.waitForTimeout(400);
          stats.reducedLoads++;
          const result = await page.evaluate(() => {
            const matches = matchMedia("(prefers-reduced-motion: reduce)").matches;
            const running = document.getAnimations().filter((a) => {
              if (a.playState !== "running") return false;
              const t = a.effect?.getComputedTiming?.();
              return t && (t.iterations === Infinity || t.duration > 50);
            });
            const names = running.map((a) => `${a.animationName || a.transitionProperty || a.constructor.name} on ${a.effect?.target?.tagName?.toLowerCase()}${a.effect?.target?.className ? "." + String(a.effect.target.className).split(" ")[0] : ""}`);
            const smooth = getComputedStyle(document.documentElement).scrollBehavior === "smooth";
            const video = document.querySelectorAll("video[autoplay]").length;
            const hidden = [...document.querySelectorAll("[data-reveal], .reveal")].filter((e) => +getComputedStyle(e).opacity < 0.95).length;
            // Hover and scroll changes start later, so look at what is declared too.
            const slow = [...document.querySelectorAll("body *")].filter((e) => ["", "::before", "::after"].some((part) => getComputedStyle(e, part || null).transitionDuration.split(",").some((d) => parseFloat(d) > 0.05)));
            for (const e of slow.slice(0, 5)) names.push(`transition declared on ${e.tagName.toLowerCase()}.${String(e.className.baseVal ?? e.className).split(" ")[0]}`);
            return { matches, names, smooth, video, hidden };
          });
          if (!result.matches) note(name, width, path, "reduced-motion", "media query did not match");
          for (const n of result.names) note(name, width, path, "reduced-motion", `animation still running: ${n}`);
          if (result.smooth) note(name, width, path, "reduced-motion", "smooth scrolling is on");
          if (result.video) note(name, width, path, "reduced-motion", "autoplaying video");
          if (result.hidden) note(name, width, path, "reduced-motion", `${result.hidden} reveal elements still faded`);
          await page.close();
        }
        await rm.close();
      }
      await context.close();
      console.log(`  ${width}px done, ${issues.filter((i) => i.browser === name && i.width === width).length} issues`);
      await writeFile(join(out, "results.json"), JSON.stringify({ stats, widths, browsers, paths, issues }, null, 2));
    }
    await browser.close();
  }

  // Internal links and anchors (once, against the served build).
  const internalFailures = [];
  for (const [key, sources] of internalLinks) {
    const [path, hash] = [key.replace(/#.*/, ""), key.includes("#") ? key.slice(key.indexOf("#") + 1) : ""];
    const res = await fetch(origin + path, { redirect: "manual" });
    const from = [...sources][0];
    if (res.status !== 200 && !(res.status === 308 && path.endsWith(".html"))) internalFailures.push(`${key} (from ${from}) -> HTTP ${res.status}`);
    else if (hash && ids.has(path || "/") && !ids.get(path || "/").has(decodeURIComponent(hash)))
      internalFailures.push(`${key} (from ${from}) -> no element with id "${hash}"`);
    else if (parts === 1 && hash && !ids.has(path || "/") && res.status === 200 && !/\.(js|css|json|txt|xml|png|jpg|webp|svg|pdf)$/.test(path))
      internalFailures.push(`${key} (from ${from}) -> page was not crawled`);
  }
  // /download#macos, #windows, #linux are state tokens read by download.js, not element ids.
  const downloadJs = await readFile(join(web, "download.js"), "utf8");
  const stateTokens = /location\.hash/.test(downloadJs) ? new Set(["/download#macos", "/download#windows", "/download#linux"]) : new Set();
  for (const f of internalFailures.filter((f) => !stateTokens.has(f.split(" ")[0]))) note("all", 0, "", "internal link", f);

  // External links: syntax always, HEAD only when asked.
  const externalReport = [];
  for (const [href, from] of externalLinks) {
    let u;
    try {
      u = new URL(href);
    } catch {
      note("all", 0, from, "external link", `invalid URL ${href}`);
      continue;
    }
    if (u.protocol === "mailto:") {
      if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(decodeURIComponent(u.pathname))) note("all", 0, from, "external link", `bad mailto ${href}`);
      continue;
    }
    if (u.protocol !== "https:") note("all", 0, from, "external link", `not https: ${href}`);
    externalReport.push({ href, from, status: null });
  }
  if (process.env.AUDIT_EXTERNAL === "1") {
    for (const entry of externalReport) {
      const base = entry.href.replace(/#.*/, "");
      try {
        const res = await fetch(base, { method: "HEAD", redirect: "follow", signal: AbortSignal.timeout(15000), headers: { "User-Agent": "Mozilla/5.0 (link check)" } });
        entry.status = res.status;
      } catch (e) {
        entry.status = `error: ${e.cause?.code || e.message}`;
      }
    }
  }
  await writeFile(join(out, "external-links.json"), JSON.stringify(externalReport, null, 2));
  await writeFile(join(out, "results.json"), JSON.stringify({ stats, widths, browsers, paths, issues }, null, 2));

  const grouped = new Map();
  for (const i of issues) {
    const key = `${i.kind}: ${i.detail}`;
    if (!grouped.has(key)) grouped.set(key, []);
    grouped.get(key).push(i);
  }
  for (const [key, list] of grouped) {
    const where = [...new Set(list.map((i) => `${i.browser}@${i.width}${i.path}`))];
    console.log(`ISSUE ${key}\n   x${list.length}: ${where.slice(0, 4).join(", ")}${where.length > 4 ? ", ..." : ""}`);
  }
  console.log(`\n${stats.loads} page loads, ${stats.tabStops} tab stops, ${stats.reducedLoads} reduced-motion loads, ${internalLinks.size} internal link targets, ${externalLinks.size} external links; ${issues.length} issue reports (${grouped.size} distinct). Results: ${join(out, "results.json")}`);
  process.exitCode = issues.length ? 1 : 0;
} finally {
  site.close();
  if (!process.env.AUDIT_OUT) await rm(temp, { recursive: true, force: true });
}
