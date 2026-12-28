// Tablet width (641-900 px): the preview keeps the window's width, settings are a drawer that starts
// closed, opens from the workspace, never leaves the window, and closes with Escape. Chromium, Firefox, WebKit.
//
//   node scripts/check-tablet.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, firefox, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { still, within } from "./ui-wait.mjs";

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
    for (const theme of ["light", "dark"]) for (const [width, height] of [[760, 800], [680, 760], [360, 640]]) {
      const context = await browser.newContext({ viewport: { width, height }, colorScheme: theme, reducedMotion: "reduce" });
      await context.addInitScript(toolDoubles);
      const page = await context.newPage();
      const where = `${engine} ${width}px ${theme}`;
      await page.goto(base);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate(() => (window.__tool = "convert"));
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Convert images");
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { level: 1, name: "Convert images" }).waitFor();
      await page.locator("main button.choose:visible").first().click();
      await page.locator(".image-stage, .stage-frame").first().waitFor();
      const stage = await still(() => page.locator(".image-stage, .stage-frame").first().boundingBox(), 400);
      const main = await page.locator("main").boundingBox();
      assert(stage.width >= main.width - 120, `${where}: the preview is only ${stage.width}px of ${main.width}px`);
      assert(stage.height >= 160, `${where}: the preview is only ${stage.height}px tall`);
      assert.equal(await page.locator(".tw-settings").isVisible(), false, `${where}: settings start closed`);
      await page.locator(".tw-settings-open").click();
      await page.locator(".tw-settings").waitFor();
      const drawer = await still(() => page.locator(".tw-settings").boundingBox(), 450); // it slides in
      assert(drawer.x >= 0 && drawer.x + drawer.width <= width + 0.5, `${where}: the drawer leaves the window ${JSON.stringify(drawer)}`);
      assert(drawer.width >= 280, `${where}: the drawer is cramped at ${drawer.width}px`);
      await page.locator(".tw-settings").getByRole("button", { name: "WebP", exact: true }).waitFor();
      // The primary action stays reachable while the drawer is open.
      const action = await page.locator(".tool-action-bar button.primary").boundingBox();
      assert(action.y + action.height <= height + 0.5 && action.x + action.width <= width + 0.5, `${where}: the action leaves the window`);
      await page.locator(".tw-settings button, .tw-settings [tabindex]").first().focus();
      await page.keyboard.press("Escape");
      assert.ok(await within(2000, async () => !(await page.locator(".tw-settings").isVisible())), `${where}: Escape closes the drawer`);
      assert.equal(await page.locator(".tw-settings-open").isVisible(), true, `${where}: settings can be reopened`);
      await context.close();
      checked++;
    }
  } finally { await browser.close(); }
}
server.close();
console.log(`Tablet layout holds (${checked} engine, width and theme combinations: ${engines.join(", ")}).`);
