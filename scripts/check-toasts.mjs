// Notifications: always inside the app's content region (never under the top bar), readable at every
// width in both themes, stacked without covering controls, dismissible from the keyboard, and errors
// stay until dismissed. Runs in Chromium, Firefox and WebKit.
//
//   node scripts/check-toasts.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, firefox, webkit } from "../website/node_modules/playwright/index.mjs";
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
const engines = process.env.FILEWIRL_TEST_BROWSER ? [process.env.FILEWIRL_TEST_BROWSER] : ["chromium", "firefox", "webkit"];
const launchers = { chromium, firefox, webkit };
const sizes = [[1160, 780], [760, 800], [360, 640]];
let checked = 0;

for (const engine of engines) {
  const browser = await launchers[engine].launch({ headless: true });
  try {
    for (const [width, height] of sizes) for (const theme of ["light", "dark"]) {
      const context = await browser.newContext({ viewport: { width, height }, colorScheme: theme, reducedMotion: "reduce" });
      await context.addInitScript(toolDoubles);
      const page = await context.newPage();
      const where = `${engine} ${width}px ${theme}`;
      await page.goto(base);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      // Settings is a sidebar entry; below the wide layout the sidebar may be collapsed.
      if (!(await page.getByRole("button", { name: "Settings", exact: true }).first().isVisible())) await page.locator("button.sidebar-toggle").click();
      await page.getByRole("button", { name: "Settings", exact: true }).first().click();
      await page.getByRole("button", { name: "Advanced", exact: true }).first().click();
      await page.getByRole("button", { name: "Copy", exact: true }).waitFor();
      await page.evaluate(() => { Object.defineProperty(navigator, "clipboard", { value: { writeText: async () => {} }, configurable: true }); });
      await page.getByRole("button", { name: "Copy", exact: true }).click();
      const toast = page.locator(".toast", { hasText: "Diagnostics copied" });
      await toast.waitFor({ timeout: 3000 });
      await page.waitForTimeout(250);
      const box = await toast.boundingBox();
      const bar = await page.locator("main .topbar").boundingBox();
      assert(box.y >= bar.y + bar.height, `${where}: the notification starts under the top bar (${box.y} vs ${bar.y + bar.height})`);
      assert(box.x >= 0 && box.x + box.width <= width + 0.5 && box.y + box.height <= height, `${where}: the notification leaves the window ${JSON.stringify(box)}`);
      const text = await toast.evaluate((el) => { const s = getComputedStyle(el); return [s.color, s.backgroundColor]; });
      assert.notEqual(text[0], text[1], `${where}: text and background match`);
      const topAt = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.closest(".toast") !== null, [box.x + box.width / 2, box.y + box.height / 2]);
      assert(topAt, `${where}: something covers the notification`);
      // Keyboard: focus it and press Escape.
      await toast.focus();
      await page.keyboard.press("Escape");
      await toast.waitFor({ state: "detached", timeout: 2000 });

      // Once per engine, at a natural pace: a message that replaces another gets its own full
      // time, and dismissing one from the keyboard does not leave the next one open for good.
      if (width === sizes[0][0] && theme === "light") {
        const copy = page.getByRole("button", { name: "Copy", exact: true });
        await page.mouse.move(5, height - 5);
        await copy.click();
        await page.mouse.move(5, height - 5);
        await toast.waitFor();
        await page.waitForTimeout(3500);
        await copy.click();
        await page.mouse.move(5, height - 5);
        await page.waitForTimeout(3000);
        assert(await toast.isVisible(), `${where}: a replaced notification closed on the old one's timer`);
        await toast.waitFor({ state: "detached", timeout: 4500 });
      }

      // An error stays put until dismissed.
      await page.evaluate(() => {
        const invoke = window.__TAURI_INTERNALS__.invoke;
        window.__TAURI_INTERNALS__.invoke = (c, ...a) => (c === "temporary_clear" ? Promise.reject("Access to the temporary folder was denied.") : invoke(c, ...a));
      });
      await page.getByRole("button", { name: "Clear", exact: true }).first().click();
      const failed = page.getByRole("alert").filter({ hasText: "Temporary files could not be cleared" });
      await failed.waitFor({ timeout: 3000 });
      await page.waitForTimeout(6500);
      assert(await failed.isVisible(), `${where}: an error closed itself`);
      // Something else going well does not hide an unread problem.
      await page.getByRole("button", { name: "Copy", exact: true }).click();
      await toast.waitFor({ timeout: 3000 });
      assert(await failed.isVisible(), `${where}: a success replaced an unread error`);
      await failed.getByRole("button", { name: /^Dismiss/ }).click();
      await failed.waitFor({ state: "detached", timeout: 2000 });
      await context.close();
      checked++;
    }
  } finally { await browser.close(); }
}
server.close();
console.log(`Notifications hold at ${checked} engine, width and theme combinations (${engines.join(", ")}).`);
