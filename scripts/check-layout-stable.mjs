// The stage and the settings stay where they are when a status line appears under the preview
// (preview requested, settings changed, result saved). Runs in Chromium, Firefox and WebKit.
//
//   node scripts/check-layout-stable.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, firefox, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { still } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  try {
    const path = resolve(web, "." + new URL(req.url, "http://x").pathname.replace(/^\/$/, "/index.html"));
    if (!path.startsWith(web + sep) || !types[extname(path)] || !(await stat(path)).isFile()) throw Error();
    res.writeHead(200, { "content-type": types[extname(path)] });
    res.end(await readFile(path));
  } catch { res.writeHead(404); res.end(); }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const engines = process.env.FILEWIRL_TEST_BROWSER ? [process.env.FILEWIRL_TEST_BROWSER] : ["chromium", "firefox", "webkit"];
const launchers = { chromium, firefox, webkit };
let checked = 0;
for (const engine of engines) {
  const browser = await launchers[engine].launch({ headless: true });
  try {
    for (const [width, height] of [[1160, 780], [760, 800]]) {
      const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
      await context.addInitScript(toolDoubles);
      const page = await context.newPage();
      await page.goto(base);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate(() => (window.__tool = "convert"));
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Convert images");
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { level: 1, name: "Convert images" }).waitFor();
      await page.locator("main button.choose:visible").first().click();
      await page.locator(".image-stage").first().waitFor();
      const measure = () => page.evaluate(() => {
        const r = (s) => { const e = document.querySelector(s); if (!e) return null; const b = e.getBoundingClientRect(); return [Math.round(b.top * 10) / 10, Math.round(b.height * 10) / 10]; };
        return { stage: r(".image-stage"), settings: r(".inspector"), bar: r(".tool-action-bar") };
      });
      const before = await still(measure, 500);
      await page.getByRole("button", { name: /Preview selected image|Update edit preview/ }).click();
      await page.getByText(/Preview only\. Nothing saved|Settings changed/).first().waitFor({ timeout: 4000 });
      const after = await still(measure, 300);
      for (const key of ["stage", "settings", "bar"]) {
        assert.deepEqual(after[key]?.[0], before[key]?.[0], `${engine} ${width}px: ${key} moved from ${before[key]} to ${after[key]}`);
      }
      assert(Math.abs(after.stage[1] - before.stage[1]) <= 1, `${engine} ${width}px: the stage changed height ${before.stage} → ${after.stage}`);
      await context.close();
      checked++;
    }

    // A window that grows from small, as a new one does on Linux, unfolds the sidebar at
    // once: while it slid open, the tools passed through another number of columns.
    const context = await browser.newContext({ viewport: { width: 800, height: 600 }, reducedMotion: "no-preference" });
    await context.addInitScript(toolDoubles);
    const page = await context.newPage();
    await page.goto(base);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await page.keyboard.press("Control+3");
    await page.getByRole("heading", { level: 1, name: "PDF tools" }).waitFor();
    await page.waitForTimeout(500);
    await page.evaluate(() => {
      window.__columns = [];
      const look = () => {
        const grid = [...document.querySelectorAll(".catalog-grid")].find((g) => g.offsetParent);
        if (innerWidth === 1160) window.__columns.push(getComputedStyle(grid).gridTemplateColumns.split(" ").length);
        requestAnimationFrame(look);
      };
      look();
    });
    await page.setViewportSize({ width: 1160, height: 780 });
    await page.waitForFunction(() => window.__columns.length);
    await page.waitForTimeout(700);
    const columns = await page.evaluate(() => [...new Set(window.__columns)]);
    assert.equal(columns.length, 1, `${engine}: the tools were drawn in ${columns.join(", then ")} columns while the window grew`);
    await context.close();
    checked++;
  } finally { await browser.close(); }
}
server.close();
console.log(`The layout holds still when status lines appear (${checked} engine and width combinations: ${engines.join(", ")}).`);
