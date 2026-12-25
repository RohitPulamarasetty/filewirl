// Dragging the navigation panel handle must resize it without selecting text,
// and must not turn off ordinary text selection elsewhere. Runs against the
// built Studio page with the native side stubbed.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit, firefox } from "../website/node_modules/playwright/index.mjs";
const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  try {
    const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
    if (!path.startsWith(web + sep) || !types[extname(path)] || !(await stat(path)).isFile()) throw Error();
    res.writeHead(200, { "content-type": types[extname(path)], "cache-control": "no-store" });
    res.end(await readFile(path));
  } catch { res.writeHead(404); res.end(); }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const engines = { chromium, webkit, firefox };
const which = (process.env.FILEWIRL_TEST_BROWSER ?? "chromium").split(",");
let failed = false;
for (const name of which) {
  const browser = await engines[name].launch({ headless: true });
  try {
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, reducedMotion: "reduce" });
    await context.addInitScript(() => {
      try { localStorage.setItem("filewirl-welcomed-v1", "yes"); } catch {}
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
        transformCallback: () => 1, unregisterCallback: () => {},
        invoke: async (command) => {
          if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
          if (command === "history_list") return { enabled: false, retention_days: 30, available: true, entries: [] };
          if (["pdf_selection", "file_selection", "utility_selection", "compatible_image_tools"].includes(command)) return [];
          return null;
        },
      };
    });
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(base);
    await page.getByRole("heading", { name: "What would you like to do?", exact: true }).waitFor();
    const handle = page.getByRole("separator", { name: "Navigation width" });
    const nav = page.getByRole("navigation", { name: "File tools" });
    const selected = () => page.evaluate(() => String(getSelection()));
    const width = () => handle.evaluate((h) => Number(h.getAttribute("aria-valuenow")));
    const box = await handle.boundingBox();
    const y = 300;
    const x = box.x + box.width / 2;

    // 1. A drag that sweeps across the sidebar text resizes and selects nothing.
    const before = await width();
    await page.mouse.move(x, y);
    await page.mouse.down();
    for (let i = 1; i <= 12; i++) await page.mouse.move(x + i * 6, y - i * 5, { steps: 2 });
    // Selection is checked while the button is still down: that is when the
    // original defect showed (the sweep selected the sidebar's text).
    assert.equal(await selected(), "", `${name}: text selected during the drag`);
    await page.mouse.up();
    assert.ok((await width()) > before, `${name}: drag widened the panel`);
    assert.equal(await selected(), "", `${name}: dragging selected text`);

    // 2. Drag far beyond both limits: clamped, still no selection.
    const b2 = await handle.boundingBox();
    await page.mouse.move(b2.x + 3, 300);
    await page.mouse.down();
    await page.mouse.move(1270, 20, { steps: 8 });
    await page.mouse.move(-50, 700, { steps: 8 });
    await page.mouse.up();
    const min = Number(await handle.getAttribute("aria-valuemin")), max = Number(await handle.getAttribute("aria-valuemax"));
    const w = await width();
    assert.ok(w >= min && w <= max, `${name}: width ${w} within ${min}..${max}`);
    assert.equal(await selected(), "", `${name}: out-of-bounds drag selected text`);

    // 3. A selection made before the drag is not extended by it.
    const text = nav.getByRole("button").first();
    await text.dblclick();
    const b3 = await handle.boundingBox();
    await page.mouse.move(b3.x + 3, 300);
    await page.mouse.down();
    await page.mouse.move(b3.x + 40, 600, { steps: 6 });
    await page.mouse.up();
    assert.equal(await selected(), "", `${name}: drag left a selection`);

    // 4. Rapid repeated drags leave no stuck state.
    for (let k = 0; k < 15; k++) {
      // The panel eases to its new width after each drag; aim at the handle once it has settled.
      let b = await handle.boundingBox();
      for (let i = 0; i < 20; i++) {
        await page.waitForTimeout(40);
        const next = await handle.boundingBox();
        const settled = Math.abs(next.x - b.x) < 0.5;
        b = next;
        if (settled) break;
      }
      await page.mouse.move(b.x + 3, b.y + 100);
      await page.mouse.down();
      await page.mouse.move(b.x + 3 + (k % 2 ? -20 : 20), b.y + 300);
      await page.mouse.up();
    }
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).userSelect), await page.evaluate(() => getComputedStyle(document.documentElement).userSelect), "no stuck drag state");
    assert.equal(await selected(), "", `${name}: repeated drags selected text`);

    // 5. Ordinary selection still works outside a drag (not disabled globally).
    const heading = page.getByRole("heading", { name: "What would you like to do?", exact: true });
    await heading.dblclick();
    assert.notEqual(await selected(), "", `${name}: normal text selection is still possible`);
    const userSelect = await heading.evaluate((e) => getComputedStyle(e).userSelect);
    assert.notEqual(userSelect, "none", `${name}: content text is selectable`);

    // 6. Keyboard resizing and reset still work.
    await handle.focus();
    const k0 = await width();
    await page.keyboard.press("ArrowRight");
    assert.equal(await width(), Math.min(max, k0 + 10));
    await page.keyboard.press("Home");
    assert.equal(await width(), 216);

    // 7. The narrow sidebar shows an icon for every entry, the theme switch included.
    const mod = process.platform === "darwin" ? "Meta" : "Control";
    await page.keyboard.press(`${mod}+\\`);
    await page.locator(".sidebar-collapsed").waitFor();
    for (const theme of [1, 2]) {
      const buttons = page.locator(".sidebar-collapsed aside button");
      assert.ok(await buttons.count() > 12, `${name}: narrow sidebar buttons found`);
      const missing = await buttons.evaluateAll((all) =>
        all.filter((b) => b.getClientRects().length && ![...b.querySelectorAll("svg, img")].some((i) => i.getBoundingClientRect().width >= 12)).map((b) => b.getAttribute("aria-label") || b.textContent.trim()));
      assert.deepEqual(missing, [], `${name}: narrow sidebar buttons without an icon`);
      if (theme === 1) await page.locator(".theme-toggle").first().click();
    }
    assert.deepEqual(errors, []);
    console.log(`panel resize: ${name} ok`);
  } catch (e) {
    failed = true;
    console.error(`panel resize: ${name} FAILED`, e.message);
  } finally {
    await browser.close();
  }
}
server.close();
process.exit(failed ? 1 : 0);
