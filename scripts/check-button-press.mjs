// A press on a button always counts, whatever the button does meanwhile. A finished run shows
// "Done" for a moment and then its label again; a press that began on one and ended on the other
// was lost, because a browser drops a click when the pressed element is gone (WebKit even for bare
// text). So the button itself takes the press, never something inside it.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, firefox, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  try {
    const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
    if (!path.startsWith(web + sep) || !types[extname(path)] || !(await stat(path)).isFile()) throw Error();
    res.writeHead(200, { "content-type": types[extname(path)], "cache-control": "no-store" });
    res.end(await readFile(path));
  } catch {
    res.writeHead(404);
    res.end();
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
// One tool for each screen that has a run button.
const tools = ["convert", "combine", "split", "images-pdf", "gif-frames", "checksum", "pdf-compress", "pdf-split", "pdf-sign", "data-format", "audio-convert"].filter((id) => registry.some((t) => t.id === id));
const problems = [], covered = new Set();

/** Buttons where something inside, rather than the button, would take the press. */
const inside = () => [...document.querySelectorAll("button")].flatMap((button) => {
  const box = button.getBoundingClientRect();
  if (!box.width || !box.height) return [];
  for (const node of button.querySelectorAll("*")) {
    const r = node.getBoundingClientRect(), hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    if (hit && hit !== button && button.contains(hit)) return [`<${hit.tagName.toLowerCase()}> in “${(button.getAttribute("aria-label") || button.textContent).trim().slice(0, 40)}”`];
  }
  return [];
});

async function run(name) {
  const browser = await { chromium, firefox, webkit }[name].launch();
  try {
    await Promise.all([0, 1, 2].map(async (lane) => {
      const context = await browser.newContext({ viewport: { width: 1180, height: 780 }, reducedMotion: "reduce", locale: "en-US" });
      await context.addInitScript(toolDoubles);
      // The stand-in fails one picture of every batch, and such a run never says Done.
      await context.addInitScript(() => {
        const native = window.__TAURI_INTERNALS__, answer = native.invoke;
        native.invoke = async (command, ...rest) => { const got = await answer(command, ...rest); return command === "run_job" ? { ...got, failures: [] } : got; };
      });
      const page = await context.newPage();
      const note = async (where) => { for (const what of await page.evaluate(inside)) covered.add(`${name}: ${what} takes the press`); };
      for (const id of tools.filter((_, i) => i % 3 === lane)) {
        const tool = registry.find((t) => t.id === id), where = `${name} ${id}`;
        await page.goto(base);
        await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
        if (id === tools[lane]) await note("Home");
        await page.evaluate((x) => (window.__tool = x), id);
        await page.keyboard.press("Control+k");
        await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
        await page.keyboard.press("Enter");
        await page.getByRole("heading", { level: 1, name: tool.title }).waitFor();
        await page.locator("main button.choose:visible").filter({ hasText: /^Choose (files|images|image|PDFs|PDF|GIF)$/ }).first().click();
        const button = page.locator(".tool-action-bar button.primary:visible");
        await button.waitFor();
        if (id === "pdf-sign") {
          // Needs a signature first; its bar is the same one, so only its buttons are looked at.
          await note(id);
          continue;
        }
        if (!(await within(5000, () => button.isEnabled()))) { problems.push(`${where}: could not be run`); continue; }
        await note(id);
        const label = (await button.innerText()).trim();
        await button.click();
        const ended = () => button.evaluate((b) => b.classList.contains("is-done"));
        if (!(await within(5000, ended))) { problems.push(`${where}: never showed that it was done`); continue; }
        // Press while it says Done and let go once it says its label again.
        const box = await button.boundingBox();
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
        await page.mouse.down();
        if (!(await ended())) { problems.push(`${where}: the press came too late to tell`); await page.mouse.up(); continue; }
        await button.evaluate((b) => { window.__clicks = 0; b.addEventListener("click", () => window.__clicks++, true); });
        assert(await within(5000, async () => !(await ended())), `${where}: stays on Done`);
        await page.mouse.up();
        if (!(await within(1500, () => page.evaluate(() => window.__clicks > 0)))) problems.push(`${where}: a press on “${label}” as it stopped saying Done did nothing`);
      }
      await context.close();
    }));
  } finally {
    await browser.close();
  }
}
const names = process.env.FILEWIRL_TEST_BROWSER ? [process.env.FILEWIRL_TEST_BROWSER] : ["chromium", "firefox", "webkit"];
try { for (const name of names) await run(name); } finally { server.close(); }
const all = [...problems, ...covered];
assert(!all.length, `${all.length} problems\n  ${all.slice(0, 60).join("\n  ")}`);
console.log(`A press always counts, in ${names.join(", ")}.`);
