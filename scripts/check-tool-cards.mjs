// Tool cards: one height and one text size on every category page and in All
// tools, with no description cut short, at any window width.
//
//   node scripts/check-tool-cards.mjs
//
// SHOTS=DIRECTORY also saves a picture of every page.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";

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
const pages = ["Images", "PDF", "Documents", "Presentations", "Spreadsheets", "Data and text", "Archives", "Audio", "Video", "File utilities", "All tools"];

const browser = await chromium.launch({ headless: true });
try {
  for (const [width, height] of [[1440, 900], [1000, 760], [390, 820]]) {
    const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
    await context.addInitScript(toolDoubles);
    const page = await context.newPage();
    await page.goto(base);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    const nav = page.getByRole("navigation", { name: "File tools" });
    const heights = new Map(), sizes = new Set(), cut = [];
    for (const name of pages) {
      const entry = nav.getByRole("button", { name, exact: true });
      if (!(await entry.isVisible())) await page.locator("button.sidebar-toggle").click();
      await entry.click();
      await page.locator(".catalog-tool:visible").first().waitFor();
      if (process.env.SHOTS) await page.waitForTimeout(500);
      if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/${width}-${name.replaceAll(" ", "-")}.png`, fullPage: true });
      const cards = await page.locator(".catalog-tool:visible").evaluateAll((all) => all.map((card) => {
        const small = card.querySelector("small"), title = card.querySelector("strong");
        return { title: title.textContent, height: Math.round(card.getBoundingClientRect().height), type: `${getComputedStyle(title).fontSize}/${getComputedStyle(small).fontSize}`, cut: small.scrollHeight > small.clientHeight + 1 };
      }));
      for (const card of cards) {
        heights.set(card.height, [...(heights.get(card.height) ?? []), `${name}: ${card.title}`]);
        sizes.add(card.type);
        if (card.cut) cut.push(card.title);
      }
    }
    const found = [...heights].map(([h, cards]) => `${h}px: ${cards.length}, such as ${cards[0]}`);
    console.log(`${width}px wide  ${found.join("; ")}  text ${[...sizes].join(", ")}  cut short ${cut.length}`);
    if (!process.env.MEASURE) {
      assert.equal(heights.size, 1, `cards differ in height at ${width}px`);
      assert.equal(sizes.size, 1, `text sizes differ at ${width}px`);
      assert.deepEqual(cut, [], `descriptions cut short at ${width}px`);
    }
    await context.close();
  }
} finally {
  await browser.close();
  server.close();
}
console.log("✓ tool cards share one height and text size on every page, and no description is cut short");
