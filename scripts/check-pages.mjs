// The pages around the tools: what History shows and in which order, that a tool's problem stays with
// the tool, and that a scroll which reaches the end of About does not move the page behind it.
//
//   node scripts/check-pages.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { openTool, runs } from "./tool-page.mjs";
import { settled, soon } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  const body = path.startsWith(web + sep) && types[extname(path)] ? await readFile(path).catch(() => null) : null;
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "chromium" ? chromium : webkit).launch();

/** One entry kept by the engine, or History switched off. */
const history = (enabled) => {
  const real = window.__TAURI_INTERNALS__.invoke;
  const entry = { id: "h1", at_ms: Date.now(), operation: "convert", title: "Convert images", files: 2, failed: 0, cancelled: false, input_formats: ["png"], output_formats: ["webp"], input_bytes: 5e6, output_bytes: 12e5, folder: "/Pictures", outputs: [{ name: "kept.webp", bytes: 6e5, width: 1200, height: 800, available: true }], settings: { format: "webp", quality: 80 } };
  window.__TAURI_INTERNALS__.invoke = (command, args) =>
    command === "history_list" ? Promise.resolve({ enabled, retention_days: 30, available: true, entries: enabled ? [entry] : [] })
    : command === "reveal_result" ? Promise.reject("The file is no longer there.")
    : real(command, args);
};
/** A plain click with the mouse. The test tool's own click first scrolls the page to the button. */
const sidebar = async (page, name) => {
  const button = page.locator("nav, aside").getByRole("button", { name }).first();
  // On a low window the list in the sidebar scrolls by itself.
  await button.evaluate((b) => { const list = b.closest(".rail-nav"); if (list) list.scrollTop = b.offsetTop; });
  const box = await button.boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
};

try {
  await Promise.all([[1160, 752], [1440, 900], [860, 620]].flatMap((size) => [true, false].map(async (enabled) => {
    const where = `${size.join("x")}, History ${enabled ? "on" : "off"}`;
    const page = await (await browser.newContext({ viewport: { width: size[0], height: size[1] }, reducedMotion: "reduce" })).newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(toolDoubles);
    await page.addInitScript(history, enabled);
    // The stand-in engine makes copies and refuses one picture.
    await openTool(page, base, { id: "convert", title: "Convert images" });
    await page.locator(runs).first().click();
    await page.locator("main").getByText("This file changed after it was chosen.").first().waitFor();

    await sidebar(page, "History");
    const tiles = page.locator(".history-stats"), made = page.getByRole("region", { name: "Completed files" });
    await page.getByRole("heading", { name: "History", level: 1 }).waitFor();
    if (enabled) {
      await tiles.waitFor();
      assert.equal(await made.count(), 0, `${where}: kept work is listed once, under its day`);
      // The heading, then the totals, then the work: nothing comes between the heading and the totals.
      const first = await page.evaluate(() => {
        const tiles = document.querySelector(".history-stats"), top = tiles.getBoundingClientRect().top;
        return [...document.querySelectorAll("main article, main li, main [role=alert], main section[aria-label]")].filter((e) => e.checkVisibility() && !e.contains(tiles) && e.getBoundingClientRect().top < top).map((e) => e.textContent.trim().slice(0, 60));
      });
      assert.deepEqual(first, [], `${where}: shown above the totals`);
      // What was searched for is still there after a look at another page.
      const search = page.getByPlaceholder("Search by tool, format or file name");
      await search.fill("kept");
      await sidebar(page, "Settings");
      await page.getByRole("heading", { name: "Settings", level: 1 }).waitFor();
      await sidebar(page, "History");
      await soon(() => search.inputValue(), "kept", `${where}: the search was forgotten`);
    } else {
      await made.waitFor();
      await made.getByRole("button", { name: /^Show .+ in folder$/ }).first().click();
      await page.getByRole("alert").getByText("The file is no longer there.").waitFor();
    }
    assert.equal(await page.locator("main").getByText("This file changed after it was chosen.").filter({ visible: true }).count(), 0, `${where}: a tool's problem is shown on History`);

    const behind = () => page.evaluate(() => [document.scrollingElement, document.querySelector("main")].map((e) => Math.round(e.scrollTop)));
    const before = await behind();
    await sidebar(page, /About/);
    const sheet = page.locator("dialog.about-sheet");
    await page.getByRole("heading", { name: "About Filewirl" }).waitFor();
    const at = () => page.evaluate(() => { const s = document.querySelector("dialog.about-sheet"); return Math.round(s.scrollHeight - s.clientHeight - s.scrollTop); });
    const box = await sheet.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    for (let i = 0; i < 12; i++) await page.mouse.wheel(0, 400);
    await settled(at, 300);
    const left = await at();
    assert.ok(left <= 1, `${where}: About scrolls to its end (${left} left)`);
    assert.deepEqual(await behind(), before, `${where}: the page behind About moved`);
    // It opens at its top the next time.
    await page.getByRole("button", { name: "Close About" }).click();
    await sidebar(page, /About/);
    await soon(() => sheet.evaluate((s) => s.scrollTop), 0, `${where}: About opens at its top`);
    assert.deepEqual(errors, [], where);
    await page.context().close();
  })));
  console.log("Page checks passed: History's order, problems that stay with their tool, and About's scroll, at three sizes.");
} finally {
  await browser.close();
  server.close();
}
