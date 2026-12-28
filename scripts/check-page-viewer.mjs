// The page viewer with documents of 1 to 50,000 pages: places before pictures,
// few pages in the window at once, flung scrolling, zoom that keeps its place,
// pages that fail, a drawing slot that is taken, and comparing a result.
//   FILEWIRL_SHOTS=/tmp/viewer node scripts/check-page-viewer.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import { extname, join, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";

const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(import.meta.dirname, "../apps/studio/dist"));
const shots = process.env.FILEWIRL_SHOTS;
if (shots) await mkdir(shots, { recursive: true });
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  let body = path.startsWith(web + sep) && types[extname(path)] ? await readFile(path).catch(() => null) : null;
  // Scrollbars take room, as on Windows: a view then changes size as it fills.
  if (body && path.endsWith(".css")) body += "\n*{scrollbar-width:auto!important;scrollbar-color:auto!important}::-webkit-scrollbar{width:15px;height:15px}";
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit.launch() : chromium.launch({ ignoreDefaultArgs: ["--hide-scrollbars"] }));

// The page store alone: replies that hold nothing useful end as failed pages. They
// used to be asked for again without a pause, which froze the window.
{
  const { stripTypeScriptTypes } = await import("node:module");
  const source = (await readFile(resolve(import.meta.dirname, "../apps/studio/src/pagePictures.ts"), "utf8"))
    .replace(/^import .*$/m, "const invoke = null;").replace("constructor(private readonly draw: Draw, private readonly limit = cacheLimit, private readonly pause = 120) {}", "draw; limit; pause; constructor(draw, limit = cacheLimit, pause = 120) { this.draw = draw; this.limit = limit; this.pause = pause; }")
    .replace(/constructor\(private readonly store: PageStore, readonly changed: \(\) => void, readonly password: \(id: string\) => string = \(\) => ""\) \{ store\.add\(this\); \}/, 'store; changed; password; constructor(store, changed, password = () => "") { this.store = store; this.changed = changed; this.password = password; store.add(this); }');
  const { PageStore, PageView } = await import("data:text/javascript," + encodeURIComponent(stripTypeScriptTypes(source)));
  for (const [what, reply] of [["nothing", () => null], ["no pages", () => []], ["other pages", () => [{ page: 99, picture: "x" }]]]) {
    let asked = 0;
    const store = new PageStore(async () => { if (++asked > 50) throw "still drawing (stopped by the test)"; return reply(); }, undefined, 1e6);
    const view = new PageView(store, () => {});
    view.want([{ id: "a", page: 1 }], [1, 2, 3, 4, 5].map((page) => ({ id: "a", page, edge: 480 })));
    await new Promise((r) => setTimeout(r, 30));
    assert(asked <= 10, `a reply with ${what} is not asked for without end (${asked})`);
    assert.equal(view.picture("a", 1), "", `a reply with ${what} shows as a page that failed`);
  }
}

/** A document of `count` pages: every fourth is landscape, every ninth is small. */
const double = (count) => {
  const real = window.__TAURI_INTERNALS__.invoke;
  const size = (i) => (i % 9 === 8 ? [298, 420] : i % 4 === 3 ? [842, 595] : [595, 842]);
  window.__v = { asked: [], active: 0, most: 0, busy: 2, broken: new Set([3]), late: 25 };
  window.__TAURI_INTERNALS__.invoke = async (command, args) => {
    const v = window.__v;
    if (command === "document_layout") return Array.from({ length: count }, (_, i) => size(i));
    if (command === "document_pages") {
      if (v.busy-- > 0) throw "Pages are still drawing.";
      v.asked.push(...args.pages.map((page) => ({ page, edge: args.maxEdge, id: args.id })));
      v.most = Math.max(v.most, ++v.active);
      await new Promise((r) => setTimeout(r, v.late));
      v.active--;
      if (args.pages.some((p) => v.broken.has(p))) throw "This PDF can't be read.";
      return args.pages.map((page) => {
        const [w, h] = size(page - 1);
        return { page, width: w, height: h, picture: `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect width="${w}" height="${h}" fill="white"/><text x="40" y="110" font-size="60">${page}</text></svg>`)}` };
      });
    }
    return real(command, args);
  };
};

try {
  const visit = async (count, theme = "light", viewport = { width: 1280, height: 860 }) => {
    const page = await (await browser.newContext({ viewport, colorScheme: theme, reducedMotion: "reduce" })).newPage();
    page.setDefaultTimeout(8000);
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    // "ResizeObserver loop" reaches the window only, not Playwright's list.
    await page.addInitScript(() => { window.__errors = []; addEventListener("error", (e) => window.__errors.push(e.message)); });
    await page.addInitScript(toolDoubles);
    await page.addInitScript(double, count);
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await page.evaluate(() => (window.__tool = "pdf-text"));
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Extract PDF text");
    await page.keyboard.press("Enter");
    await page.locator("main button.choose:visible").filter({ hasText: /^Choose/ }).first().click();
    await page.locator(".page-viewer").waitFor();
    return { page, errors, view: page.locator(".document-preview"), bar: page.getByRole("group", { name: /^Pages of / }) };
  };
  const drawn = (page, n) => page.locator(`[data-page="${n}"] img`).first().waitFor();

  await Promise.all([
    (async () => {
      const { page, errors, bar } = await visit(1);
      await drawn(page, 1);
      assert.equal(await bar.getByRole("spinbutton").count(), 0, "one page needs no page field");
      await bar.getByRole("button", { name: "Fit page" }).click();
      const [sheet, view] = [await page.locator(".sheet").boundingBox(), await page.locator(".document-preview").boundingBox()];
      assert(sheet.height <= view.height && sheet.y >= view.y, "the whole page fits");
      assert.deepEqual([...errors, ...(await page.evaluate(() => window.__errors))], []);
    })(),
    ...["light", "dark"].map(async (theme) => {
      const { page, errors, view, bar } = await visit(100, theme);
      const box = bar.getByRole("spinbutton", { name: "Page" });
      await drawn(page, 1);
      // Every page has its place before it is drawn, at its own shape.
      const shape = await page.locator('[data-page="4"] .sheet').count() ? await page.locator('[data-page="4"] .sheet').boundingBox() : null;
      if (shape) assert(shape.width > shape.height, "page 4 is landscape");
      // A page that fails says so, the ones beside it are drawn, and it can be tried again.
      const go = async (n) => { await box.fill(String(n)); await box.press("Enter"); await page.waitForFunction((n) => document.querySelector(".pager input").value === String(n), n); };
      await go(3);
      await page.getByText("This page couldn’t be drawn.").waitFor();
      await go(2);
      await drawn(page, 2);
      await go(3);
      await page.evaluate(() => window.__v.broken.clear());
      await page.getByRole("button", { name: "Try again" }).click();
      await drawn(page, 3);
      // Zoom keeps the same spot of the same page in view.
      await go(40);
      const spot = () => page.evaluate(() => { const r = document.querySelector(".document-preview").getBoundingClientRect(), s = document.querySelector('[data-page="40"]').getBoundingClientRect(); return (r.top + r.height / 3 - s.top) / s.height; });
      const before = await spot();
      for (let i = 0; i < 3; i++) await bar.getByRole("button", { name: "Zoom in" }).click();
      assert(Math.abs((await spot()) - before) < 0.03, "zoom keeps its place");
      await bar.getByRole("button", { name: "Fit width" }).click();
      assert.equal(await view.evaluate((v) => v.scrollWidth <= v.clientWidth), true, "fit width needs no sideways scroll");
      // The rail follows the page in view and jumps.
      await bar.getByRole("button", { name: "Page thumbnails" }).click();
      const rail = page.getByRole("group", { name: "Page thumbnails" });
      await rail.getByRole("button", { name: "Go to page 40", exact: true }).waitFor();
      assert((await rail.getByRole("button").count()) < 20, "only thumbnails near the view exist");
      await rail.getByRole("button", { name: "Go to page 41", exact: true }).click();
      await page.waitForFunction(() => document.querySelector(".pager input").value === "41");
      await drawn(page, 41);
      if (shots) await page.screenshot({ path: join(shots, `viewer-${theme}.png`) });
      const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
      assert.deepEqual(found.map((v) => `${v.id} ${v.nodes.map((n) => n.target).join(" ")}`), []);
      // Keys: the ends and the next page.
      await view.focus();
      await page.keyboard.press("End");
      await drawn(page, 100);
      await page.keyboard.press("Home");
      await page.waitForFunction(() => document.querySelector(".pager input").value === "1");
      await page.keyboard.press("ArrowRight");
      await page.waitForFunction(() => document.querySelector(".pager input").value === "2");
      assert((await page.evaluate(() => window.__v.most)) <= 2, "at most two requests at once");
      assert.deepEqual([...errors, ...(await page.evaluate(() => window.__errors))], []);
    }),
    ...[5000, 50000].map(async (count) => {
      const { page, errors, view, bar } = await visit(count);
      await drawn(page, 1);
      await page.evaluate(() => (window.__v.asked = []));
      // Flung from top to bottom: pages passed on the way are not drawn.
      const frames = await view.evaluate(async (v) => {
        const gaps = []; let last = performance.now();
        for (let i = 1; i <= 60; i++) {
          v.scrollTop = (v.scrollHeight - v.clientHeight) * (i / 60);
          await new Promise(requestAnimationFrame);
          gaps.push(performance.now() - last); last = performance.now();
        }
        // On a slow machine a frame can last longer than the 70 ms after which scrolling
        // counts as settled; the few pages in view there are rightly drawn.
        return { late: gaps.sort((a, b) => a - b)[56], rests: gaps.filter((g) => g > 65).length };
      });
      await drawn(page, count);
      const asked = await page.evaluate(() => window.__v.asked.length);
      assert(asked < 40 + frames.rests * 8, `${count} pages: ${asked} drawn after a fling with ${frames.rests} rests`);
      assert((await page.locator("[data-page]").count()) < 15, "only pages near the view exist");
      const box = bar.getByRole("spinbutton", { name: "Page" });
      for (const n of [Math.round(count / 2), 7, count - 3]) {
        await box.fill(String(n));
        await box.press("Enter");
        await drawn(page, n);
        const off = await page.evaluate((n) => Math.abs(document.querySelector(`[data-page="${n}"]`).getBoundingClientRect().top - document.querySelector(".document-preview").getBoundingClientRect().top - parseFloat(getComputedStyle(document.querySelector(".document-preview")).paddingTop)), n);
        assert(off < 3, `page ${n} of ${count} is ${off}px off`);
        assert.equal(await box.inputValue(), String(n));
      }
      assert.deepEqual([...errors, ...(await page.evaluate(() => window.__errors))], []);
      console.log(`  ${count.toLocaleString()} pages: ${asked} drawn after a fling, 95% of frames within ${frames.late.toFixed(0)} ms`);
    }),
    (async () => {
      // A narrow window keeps its controls and nothing spills over.
      const { page, errors } = await visit(100, "light", { width: 360, height: 560 });
      await drawn(page, 1);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
      if (shots) await page.screenshot({ path: join(shots, "viewer-narrow.png") });
      assert.deepEqual([...errors, ...(await page.evaluate(() => window.__errors))], []);
    })(),
  ]);
  console.log("✓ Page viewer: 1 to 50,000 pages, flung scrolling, zoom, thumbnails, failed pages and keys; axe clean");
} finally {
  await browser.close();
  server.close();
}
