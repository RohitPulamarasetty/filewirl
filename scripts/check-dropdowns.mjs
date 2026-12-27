// Dropdown behaviour on the real Studio build, in both themes at three widths:
// where the list opens, that nothing covers or clips it, the keyboard, focus,
// and that it does not stay behind when the page moves. Native answers are doubles.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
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
let browser;
const problems = [];
const pick = ['pdf-merge', 'document-convert', 'ebook-convert', 'pdf-compress', 'archive-create'];
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  for (const [width, theme] of [[1280, "light"], [900, "dark"], [390, "light"]]) {
    const context = await browser.newContext({ viewport: { width, height: 820 }, colorScheme: theme, reducedMotion: "reduce" });
    await context.addInitScript(() => {
      localStorage.setItem("filewirl-welcomed-v1", "yes");
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
        transformCallback: () => 1,
        unregisterCallback: () => {},
        convertFileSrc: (id, scheme) => `${scheme}://localhost/${id}`,
        invoke: async (command) => {
          if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
          if (["file_selection", "pdf_selection", "utility_selection"].includes(command)) return [];
          if (command === "history_list") return { enabled: false, retention_days: 30, available: true, entries: [] };
          if (command === "audio_outputs") return ["wav", "flac", "mp3", "opus", "m4a"];
          if (command === "video_outputs") return ["webm", "mkv", "mp4", "gif"];
          if (command === "system_video_outputs") return [];
          if (command === "video_codecs") return ["hevc", "prores"];
          return null;
        },
      };
    });
    const page = await context.newPage();
    let errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    for (const id of pick) {
      const tool = registry.find((t) => t.id === id);
      if (!tool) continue;
      const where = `${id} at ${width} ${theme}`;
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
      await page.keyboard.press("Enter");
      await page.waitForTimeout(80);
      const triggers = page.locator("button[role=combobox][aria-haspopup=listbox]:visible");
      for (let i = 0; i < await triggers.count(); i++) {
        const trigger = triggers.nth(i);
        const name = await trigger.getAttribute("aria-label");
        const here = `${where}: “${name}”`;
        await trigger.scrollIntoViewIfNeeded();
        await trigger.focus();
        await page.keyboard.press("ArrowDown");
        const popup = page.locator(".choice-popup");
        try { await popup.waitFor({ timeout: 2000 }); } catch { problems.push(`${here}: did not open from the keyboard`); continue; }
        const box = await popup.boundingBox();
        const vp = page.viewportSize();
        if (box.x < 0 || box.y < 0 || box.x + box.width > vp.width + 0.5 || box.y + box.height > vp.height + 0.5) problems.push(`${here}: list leaves the window ${JSON.stringify(box)}`);
        const tr = await trigger.boundingBox();
        if (process.env.DEBUG_DD) console.log(here, JSON.stringify({ box, tr, sx: await page.evaluate(() => [scrollX, innerWidth, visualViewport.offsetLeft, visualViewport.width]) }));
        const flushRight = Math.abs(box.x + box.width - (vp.width - 12)) < 1.5;
        if (Math.abs(box.x - tr.x) > 14 && box.x > 13 && !flushRight) problems.push(`${here}: list is not under its control (${box.x} vs ${tr.x})`);
        const covered = await page.evaluate(() => {
          const p = document.querySelector(".choice-popup"); const r = p.getBoundingClientRect();
          const pts = [[r.left + 8, r.top + 8], [r.right - 8, r.top + 8], [r.left + r.width / 2, r.bottom - 8]];
          return pts.filter(([x, y]) => { const e = document.elementFromPoint(x, y); return !(e && p.contains(e)); }).length;
        });
        if (covered) problems.push(`${here}: ${covered} corner(s) of the list are covered by other elements`);
        const rows = await popup.locator("[role=option]").evaluateAll((o) => o.map((x) => x.getBoundingClientRect().height));
        if (rows.some((h) => h < 24)) problems.push(`${here}: an option is shorter than 24 px (${Math.min(...rows)})`);
        const labels = await popup.locator("[role=option]").evaluateAll((o) => o.filter((x) => x.scrollWidth > x.clientWidth + 1).length);
        if (labels) problems.push(`${here}: ${labels} option label(s) overflow their row`);
        // It opens at the chosen option and stays there: WebKit used to scroll back to the search field.
        await page.waitForTimeout(150);
        const shown = await page.evaluate(() => { const o = document.querySelector(".choice-popup .highlighted")?.getBoundingClientRect(), p = document.querySelector(".choice-popup").getBoundingClientRect(); return !!o && o.top >= p.top - 1 && o.bottom <= p.bottom + 1; });
        if (!shown) problems.push(`${here}: opens with the chosen option out of view`);
        // Keyboard: down, up, End, Home stay inside the list and keep one option highlighted.
        await page.keyboard.press("End");
        const last = await page.evaluate(() => document.querySelector(".choice-popup [role=option].highlighted")?.id);
        if (!last) problems.push(`${here}: End highlights nothing`);
        else if (await page.evaluate((id) => id !== [...document.querySelectorAll(".choice-popup [role=option]:not([aria-disabled=true])")].at(-1).id, last)) problems.push(`${here}: End does not reach the last option`);
        else {
          const visible = await page.evaluate((id) => { const o = document.getElementById(id).getBoundingClientRect(), p = document.querySelector(".choice-popup").getBoundingClientRect(); return o.top >= p.top - 1 && o.bottom <= p.bottom + 1; }, last);
          if (!visible) problems.push(`${here}: the highlighted last option is scrolled out of view`);
        }
        // The page moving must not leave the list floating over the wrong place:
        // scroll the nearest scrollable ancestor and expect the list to close.
        const scrolled = await page.evaluate(() => {
          let e = document.querySelector(".choice-popup").parentElement.parentElement;
          while (e && e !== document.documentElement) {
            if (e.scrollHeight > e.clientHeight + 4 && /(auto|scroll)/.test(getComputedStyle(e).overflowY)) { e.scrollTop += 40; return true; }
            e = e.parentElement;
          }
          if (document.documentElement.scrollHeight > innerHeight + 4) { scrollBy(0, 40); return true; }
          return false;
        });
        if (scrolled && !(await within(2000, async () => !(await popup.count())))) problems.push(`${here}: the page scrolled but the open list stayed behind`);
        if (!scrolled) { if (await popup.count()) await page.keyboard.press("Escape"); }
        if (await popup.count()) await page.keyboard.press("Escape");
        if (await popup.count()) problems.push(`${here}: Escape does not close the list`);
        const focused = await page.evaluate(() => document.activeElement?.getAttribute("aria-label"));
        if (!scrolled && focused !== name) problems.push(`${here}: focus not on the control after closing (${focused})`);
        await page.evaluate(() => { document.querySelectorAll("*").forEach((e) => { if (e.scrollTop) e.scrollTop = 0; }); scrollTo(0, 0); });
      }
    }
    await context.close();
  }

  // Short windows: the list takes the side with room and never runs past the edge.
  {
    const context = await browser.newContext({ viewport: { width: 1000, height: 600 }, reducedMotion: "reduce" });
    await context.addInitScript(() => {
      localStorage.setItem("filewirl-welcomed-v1", "yes");
      window.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } }, transformCallback: () => 1, unregisterCallback: () => {}, convertFileSrc: (id, scheme) => `${scheme}://localhost/${id}`, invoke: async (command) => (command === "selection" ? { files: [], smoke: false, checksum: false, host_settings: true } : command === "history_list" ? { enabled: false, retention_days: 30, available: true, entries: [] } : null) };
    });
    const page = await context.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Merge PDFs");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(100);
    for (const height of [240, 300, 420, 700]) {
      await page.setViewportSize({ width: 1000, height });
      const trigger = page.locator("button[role=combobox][aria-haspopup=listbox]:visible").first();
      await trigger.focus();
      await page.keyboard.press("ArrowDown");
      const popup = page.locator(".choice-popup");
      await popup.waitFor();
      const box = await popup.boundingBox();
      if (box.y < -0.5 || box.y + box.height > height + 0.5) problems.push(`window ${height} px high: list runs outside it ${JSON.stringify(box)}`);
      await page.keyboard.press("Escape");
    }
    // The control low in the window (as in a long settings panel): 250-320 px of room below it
    // used to give a full-height list that ran past the bottom edge.
    await page.setViewportSize({ width: 1000, height: 850 });
    for (const y of [100, 300, 480, 520, 560, 600, 700, 800]) {
      await page.evaluate((top) => { const w = document.querySelector("button[role=combobox][aria-haspopup=listbox]").closest(".choice-select"); w.style.cssText = `position:fixed;left:300px;top:${top}px;z-index:50`; }, y);
      const trigger = page.locator("button[role=combobox][aria-haspopup=listbox]:visible").first();
      await trigger.focus();
      await page.keyboard.press("ArrowDown");
      const popup = page.locator(".choice-popup");
      await popup.waitFor();
      const box = await popup.boundingBox();
      if (process.env.DEBUG_DD) console.log(y, JSON.stringify(box), JSON.stringify(await trigger.boundingBox()));
      if (box.y < -0.5 || box.y + box.height > 850.5) problems.push(`control at ${y} px: list runs outside the window ${JSON.stringify(box)}`);
      await page.keyboard.press("Escape");
    }
    // Opened with the mouse, the keyboard still works: WebKit on a Mac gives a clicked button no focus.
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(registry.find((t) => t.id === "barcode-create").title);
    await page.keyboard.press("Enter");
    const lists = page.locator(".choice-select:not(.quiet) button[role=combobox]:visible");
    await lists.first().waitFor();
    let tried = 0;
    for (let i = 0; i < await lists.count(); i++) {
      const trigger = lists.nth(i);
      const name = await trigger.getAttribute("aria-label");
      const before = await trigger.getAttribute("data-value");
      await page.mouse.click(5, 845);
      await trigger.click();
      const popup = page.locator(".choice-popup");
      await popup.waitFor();
      const more = await popup.locator("[role=option]:not([aria-disabled=true])").count() > 1;
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("Enter");
      if (!(await within(2000, async () => !(await popup.count())))) problems.push(`“${name}” opened with the mouse: Return does not choose`);
      if (more && !(await within(2000, async () => (await trigger.getAttribute("data-value")) !== before))) problems.push(`“${name}” opened with the mouse: the arrow keys do nothing`);
      if (await popup.count()) await page.mouse.click(5, 845);
      await trigger.click();
      await page.keyboard.press("Escape");
      if (!(await within(2000, async () => !(await popup.count())))) problems.push(`“${name}” opened with the mouse: Escape does not close it`);
      tried++;
    }
    assert(tried, "no list was tried with the mouse");
    await context.close();
  }

  console.log(problems.length ? problems.join("\n") : "Dropdowns: position, stacking, keyboard and focus hold at three widths in both themes.");
  if (problems.length) process.exitCode = 1;
}
finally { await browser?.close(); server.close(); }
