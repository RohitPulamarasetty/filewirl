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
const engines = process.env.FILEWIRL_TEST_BROWSER ? process.env.FILEWIRL_TEST_BROWSER.split(",") : ["chromium", "firefox", "webkit"];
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
      const box = await still(() => toast.boundingBox());
      const bar = await page.locator("main .topbar").boundingBox();
      assert(box.y >= bar.y + bar.height, `${where}: the notification starts under the top bar (${box.y} vs ${bar.y + bar.height})`);
      assert(box.x >= 0 && box.x + box.width <= width + 0.5 && box.y + box.height <= height, `${where}: the notification leaves the window ${JSON.stringify(box)}`);
      const text = await toast.evaluate((el) => { const s = getComputedStyle(el); return [s.color, s.backgroundColor]; });
      assert.notEqual(text[0], text[1], `${where}: text and background match`);
      const topAt = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.closest(".toast") !== null, [box.x + box.width / 2, box.y + box.height / 2]);
      assert(topAt, `${where}: something covers the notification`);
      // Keyboard: focus it and press Escape. WebKit may still call the stack hovered after the card under
      // a resting pointer is gone; the messages below must close all the same.
      await page.evaluate(() => {
        const stack = document.querySelector(".toaster"), matches = stack.matches;
        stack.matches = (what) => /:hover/.test(what) || matches.call(stack, what);
      });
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
    // Work left running is followed by one notice, which leads back to the result once it is done,
    // even when Settings was opened and closed again in between.
    for (const from of ["Settings", "All tools", "another tool"]) {
      const context = await browser.newContext({ viewport: { width: 1160, height: 780 }, reducedMotion: "reduce" });
      await context.addInitScript(toolDoubles);
      const page = await context.newPage();
      await page.goto(base);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate(() => {
        window.__tool = "archive-create";
        const invoke = window.__TAURI_INTERNALS__.invoke;
        window.__TAURI_INTERNALS__.invoke = async (c, a) => {
          const result = await invoke(c, a);
          if (c === "run_file_tool" && !a.options.preview) await new Promise((r) => (window.__finish = r));
          return result;
        };
      });
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Create an archive");
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { level: 1, name: "Create an archive" }).waitFor();
      await page.getByRole("button", { name: "Choose files", exact: true }).first().click();
      await page.getByRole("radio", { name: "Smallest", exact: true }).check({ force: true });
      await page.getByRole("button", { name: "Create ZIP", exact: true }).click();
      await page.waitForFunction(() => window.__finish);
      const nav = page.getByRole("complementary", { name: "Studio navigation" });
      await nav.getByRole("button", { name: "Settings", exact: true }).click();
      await page.getByRole("status").filter({ hasText: "Working on" }).getByRole("button", { name: "Show", exact: true }).waitFor();
      await page.evaluate(() => window.__finish());
      const done = page.getByRole("status").filter({ hasText: "Finished" });
      await done.waitFor();
      if (from === "another tool") {
        // The result left with its tool, so History is where it can still be found.
        await page.keyboard.press("Control+k");
        await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Rename files");
        await page.keyboard.press("Enter");
        await page.getByRole("heading", { level: 1, name: "Rename files" }).waitFor();
        await done.getByRole("button", { name: "Show result", exact: true }).click();
        await page.getByRole("heading", { level: 1, name: "History" }).waitFor();
        await context.close();
        continue;
      }
      if (from !== "Settings") await nav.getByRole("button", { name: from, exact: true }).click();
      assert.equal(await page.locator(".toast").count(), 1, `${engine}: the run left more than one notice`);
      await done.getByRole("button", { name: "Show result", exact: true }).click();
      await page.getByRole("heading", { level: 1, name: "Create an archive" }).waitFor();
      // Coming back once reset the tool: its settings returned to the defaults and the result was gone.
      await page.getByText("meeting-notes-converted.pdf").first().waitFor();
      await page.getByRole("button", { name: "Change settings and run again", exact: true }).click();
      assert(await page.getByRole("radio", { name: "Smallest", exact: true }).isChecked(), `${engine}: the settings were reset on the way back`);
      await context.close();
    }
  } finally { await browser.close(); }
}
server.close();
console.log(`Notifications hold at ${checked} engine, width and theme combinations (${engines.join(", ")}).`);
