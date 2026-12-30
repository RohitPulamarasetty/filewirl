// What is still there after Filewirl is closed and opened again, and what is not.
// Stays: the app's own choices, favourite and recent tools. Goes: chosen files, what a
// tool was set to, passwords. Nothing kept may name a file or hold a password.
//
//   node scripts/check-restart.mjs
//   FILEWIRL_TEST_BROWSER=webkit node scripts/check-restart.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { openTool } from "./tool-page.mjs";
import { soon } from "./ui-wait.mjs";

const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(import.meta.dirname, "../apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  const body = path.startsWith(web + sep) && types[extname(path)] ? await readFile(path).catch(() => null) : null;
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch();
const context = await browser.newContext({ viewport: { width: 1280, height: 860 }, reducedMotion: "reduce", colorScheme: "light", locale: "en-US" });
await context.addInitScript(toolDoubles);
const start = async () => {
  const page = await context.newPage();
  page.setDefaultTimeout(10_000);
  await page.goto(base);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  return page;
};
const side = (page, name) => page.locator("nav, aside").getByRole("button", { name, exact: true }).first();
const theme = (page) => page.evaluate(() => document.documentElement.dataset.theme);
const SECRET = "correct horse 7391";

// A first run: change the app, star a tool, and leave work in two tools.
let page = await start();
assert.equal(await theme(page), "light");
await page.getByRole("button", { name: "Switch to dark theme" }).first().click();
await soon(() => theme(page), "dark", "the theme did not change");
await side(page, "PDF").click();
await page.getByRole("button", { name: "List view", exact: true }).filter({ visible: true }).first().click();
await page.getByRole("button", { name: /favourite/i }).filter({ visible: true }).first().click();
const star = await page.evaluate(() => localStorage.getItem("filewirl-favourite-tools"));
assert.equal(JSON.parse(star).length, 1, "no tool was starred");
await openTool(page, base, { id: "pdf-protect", title: "Protect PDF" }, false);
for (const box of await page.locator('main input[type="password"]:visible').all()) await box.fill(SECRET);
await openTool(page, base, { id: "resize", title: "Resize images" }, false);
const width = page.locator("main").getByRole("spinbutton", { name: /width/i }).first();
const usual = await width.inputValue();
await width.fill("777");
await width.blur();
const kept = await page.evaluate(() => JSON.stringify({ ...localStorage, ...sessionStorage }));
for (const word of [SECRET, "harbour-at-dawn", "annual-report"]) assert.equal(kept.includes(word), false, `“${word}” was written to disk`);
// Every entry there may be; a new one has to be thought about here first.
const known = ["catalog-view", "favourite-tools", "interface-scale", "recent-tools", "support-v1", "theme", "tool-uses", "update-last", "welcomed-v1"];
assert.deepEqual(Object.keys(JSON.parse(kept)).map((k) => k.replace("filewirl-", "")).filter((k) => !known.includes(k)), [], "something else was kept");
await page.close();

// Opened again.
page = await start();
assert.equal(await theme(page), "dark", "the theme was forgotten");
assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-favourite-tools")), star, "the starred tool was forgotten");
await side(page, "PDF").click();
await soon(() => page.getByRole("button", { name: "List view", exact: true }).filter({ visible: true }).first().getAttribute("aria-pressed"), "true", "the list view was forgotten");
assert.equal(await page.locator(".selection-summary:visible").count(), 0, "PDFs from last time are still chosen");
await side(page, "Images").click();
assert.equal(await page.locator(".selection-summary:visible").count(), 0, "images from last time are still chosen");
await openTool(page, base, { id: "resize", title: "Resize images" }, false);
assert.equal(await page.locator("main").getByRole("spinbutton", { name: /width/i }).first().inputValue(), usual, "a tool kept last time's setting");
await browser.close();
server.close();
console.log("Restart checks passed: the app's choices and favourites stay; files, tool settings and passwords do not.");
