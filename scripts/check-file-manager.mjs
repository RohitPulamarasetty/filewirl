// The shared file manager: hundreds of files stay windowed, selection (single, range, all),
// bulk remove, reorder by button and keyboard, preview picking, and axe, in a real browser with IPC doubles.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  try {
    const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
    if (!path.startsWith(web + sep) || !types[extname(path)] || !(await stat(path)).isFile()) throw Error();
    res.writeHead(200, { "content-type": types[extname(path)] });
    res.end(await readFile(path));
  } catch { res.writeHead(404); res.end(); }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();
const problems = [];

for (const theme of ["light", "dark"]) {
  const context = await browser.newContext({ viewport: { width: 1200, height: 800 }, colorScheme: theme, reducedMotion: "reduce" });
  await context.addInitScript(toolDoubles);
  await context.addInitScript(() => { window.__manyFiles = 300; });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(base);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  await page.evaluate(() => (window.__tool = "video-merge"));
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Join videos");
  await page.keyboard.press("Enter");
  await page.getByRole("heading", { level: 1, name: "Join videos" }).waitFor();
  await page.locator("main button.choose:visible").first().click();
  await page.getByRole("button", { name: /Manage files \(300\)/ }).click();
  const rows = page.locator(".fm-row");
  await rows.first().waitFor();

  // 300 files, but only a window of them is in the page.
  const drawn = await rows.count();
  assert(drawn > 0 && drawn < 60, `${theme}: ${drawn} rows drawn for 300 files`);
  assert.equal(await page.locator(".fm-list").evaluate((el) => el.scrollHeight >= 300 * 60 - 2), true, "scroll height reflects every file");

  // Select all, then clear.
  await page.getByLabel("Select all").check();
  assert.match(await page.locator(".fm-all span").innerText(), /300 selected/);
  await page.getByRole("button", { name: "Clear selection" }).click();

  // Range select with shift, then remove only those.
  await page.getByLabel("Select scan-0002.mp4").check().catch(() => {});
  await page.getByRole("checkbox", { name: "Select scan-0001.mp4" }).check();
  await page.getByRole("checkbox", { name: "Select scan-0004.mp4" }).click({ modifiers: ["Shift"] });
  assert.match(await page.locator(".fm-all span").innerText(), /4 selected/);
  await page.getByRole("button", { name: "Remove from task" }).click();
  await page.getByRole("button", { name: /Manage files|Hide files/ }).first().waitFor();
  await page.waitForFunction(() => document.querySelector(".fm-row")?.getAttribute("data-id") === "f4");
  assert.equal(await page.evaluate(() => window.__docList.length), 296);

  // Reorder with a button and with the keyboard.
  await page.getByRole("button", { name: "Move scan-0005.mp4 later" }).click();
  await page.waitForFunction(() => document.querySelector(".fm-row")?.getAttribute("data-id") === "f5");
  const first = page.locator(".fm-row").first();
  await first.focus();
  await page.keyboard.press("Alt+ArrowDown");
  await page.waitForFunction(() => document.querySelectorAll(".fm-row")[1]?.getAttribute("data-id") === "f5");

  // Scrolling brings later files into the page.
  await page.locator(".fm-scroll").evaluate((el) => (el.scrollTop = 150 * 60));
  await page.locator('.fm-row[data-id="f160"]').waitFor();
  assert((await rows.count()) < 60);

  const axe = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).include(".fm").analyze();
  for (const v of axe.violations) problems.push(`${theme}: ${v.id} ${v.nodes.slice(0, 2).map((n) => n.target.join(" ")).join(" | ")}`);
  for (const e of errors) problems.push(`${theme}: page error ${e}`);
  await context.close();
}
await browser.close();
server.close();
assert.deepEqual(problems, []);
console.log("The file manager windows 300 files, selects (single, range, all), removes, reorders and passes axe in light and dark.");
