// The Windows/Linux radial window and Studio's hand-off, with IPC doubles.
// Native window placement, shell menus and processing are verified separately;
// these checks establish what the pages do with each native answer.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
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
const axe = async (page, where) => {
  const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
  assert.deepEqual(found.map((v) => v.id), [], `${where}: ${JSON.stringify(found.map((v) => v.nodes.map((n) => n.target)))}`);
};

const doubles = ({ handoff }) => {
  const slot = (id, title, kind) => ({ id, title, detail: `${title} detail`, operation: kind ? { kind } : null });
  try { localStorage.setItem("filewirl-welcomed-v1", "yes"); } catch {}
  window.__calls = [];
  window.__channels = {};
  let callbacks = 0;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
    transformCallback: () => ++callbacks,
    unregisterCallback: () => {},
    invoke: async (command, args) => {
      window.__calls.push([command, args]);
      if (command === "wirl_load")
        return { names: ["Ünïcode photo — a very long name that has to wrap inside the hub.png"], count: 1, working: false, slots: [
          slot("image.webp", "WebP", "image"), slot("image.compress", "Compress…", "studio"), slot("image.jpeg", "JPEG", "image"),
          slot("", "", null), slot("", "", null), slot("more", "More tools", "more_tools"),
        ] };
      if (command === "wirl_run") return new Promise((r) => (window.__finish = r));
      if (command === "subscribe_handoff") { window.__channels.handoff = args.updates; return null; }
      if (command === "accept_handoff") return handoff;
      if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: false };
      if (command === "compatible_image_tools") return ["convert", "compress", "resize"];
      if (command === "pdf_selection" || command === "file_selection" || command === "utility_selection") return [];
      if (command === "notification_get") return { supported: true, preferences: { completed: true, batch: true, failed: true, update: true } };
      if (command === "integration_status") return { supported: true, enabled: false };
      if (command === "history_list") return { enabled: true, retention_days: 30, available: true, entries: [] };
      return null;
    },
  };
};

let browser;
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  for (const theme of ["light", "dark"]) {
    const context = await browser.newContext({ viewport: { width: 420, height: 420 }, colorScheme: theme, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    const page = await context.newPage(), errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`${base}/wirl.html`);
    const items = page.getByRole("menuitem");
    await page.getByRole("menuitem", { name: "WebP" }).waitFor();
    // Three real actions and More tools: four wedges share the whole ring, with no empty positions.
    assert.equal(await items.count(), 4, "only real positions are drawn");
    assert.deepEqual(await items.evaluateAll((list) => list.map((b) => b.getAttribute("aria-disabled"))), [null, null, null, null]);
    assert.equal(await items.nth(3).getAttribute("aria-label"), "More tools");
    const focused = () => page.evaluate(() => document.activeElement.getAttribute("aria-label"));
    assert.equal(await focused(), "WebP");
    await page.keyboard.press("ArrowLeft");
    assert.equal(await focused(), "More tools");
    await page.keyboard.press("ArrowLeft");
    assert.equal(await focused(), "JPEG");
    // Four wedges around the ring: all inside the window, centres well apart, first at the top.
    const boxes = await items.evaluateAll((list) => list.map((b) => b.getBoundingClientRect().toJSON()));
    const centres = boxes.map((a) => [a.x + a.width / 2, a.y + a.height / 2]);
    for (const [i, a] of boxes.entries()) {
      assert.ok(a.left >= 0 && a.top >= 0 && a.right <= 420 && a.bottom <= 420, `position ${i} outside`);
      for (const c of centres.slice(i + 1)) assert.ok(Math.hypot(centres[i][0] - c[0], centres[i][1] - c[1]) > 60, "positions too close");
    }
    assert.ok(centres[0][1] < centres[2][1] && Math.abs(centres[0][0] - centres[2][0]) < 1, "first position is at the top");
    // Labels fit inside their wedge.
    const labels = await page.locator(".seg .label").evaluateAll((list) => list.map((t) => t.getBBox().width));
    assert.ok(labels.every((w) => w < 118), `a label is too wide: ${labels}`);
    assert.equal(await page.locator(".disc").evaluate((e) => getComputedStyle(e).animationName), "none", "reduced motion");
    await axe(page, `wirl ${theme}`);
    await page.keyboard.press("5");
    assert.equal(await page.evaluate(() => window.__calls.some(([c]) => c === "wirl_run" || c === "wirl_open_studio")), false, "no fifth position");
    await page.keyboard.press("2");
    assert.deepEqual(await page.evaluate(() => window.__calls.at(-1)), ["wirl_open_studio", { slot: 1 }]);
    await page.keyboard.press("1");
    await page.getByRole("button", { name: "Cancel" }).click();
    assert.equal(await page.evaluate(() => window.__calls.at(-1)[0]), "wirl_cancel");
    await page.evaluate(() => window.__finish({ names: ["photo.webp"], made: 1, failures: [], cancelled: false }));
    await page.getByRole("button", { name: "Show in folder" }).waitFor();
    await axe(page, `wirl result ${theme}`);
    await page.keyboard.press("Escape");
    assert.equal(await page.evaluate(() => window.__calls.at(-1)[0]), "wirl_close");
    assert.deepEqual(errors, []);
    await context.close();
  }

  // Studio takes a hand-off: the files become the selection and the tool opens.
  const file = (id, name) => ({ id, name, info: { format: "png", width: 640, height: 480, bytes: 1000, alpha: true, icc: false, editable: true } });
  for (const [handoff, heading] of [
    [{ tool: "resize", files: [file("b", "second.png"), file("a", "first.png")], pdfs: 0, others: 0, skipped: [] }, /second\.png/],
    [{ tool: "pdf-split", files: null, pdfs: 1, others: 0, skipped: [] }, /Split PDF/],
  ]) {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    await context.addInitScript(doubles, { handoff });
    const page = await context.newPage(), errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(base);
    await page.waitForFunction(() => window.__channels.handoff);
    // The native side signals through the channel it was given.
    await page.evaluate(() => window.__channels.handoff.onmessage(null));
    await page.getByText(heading).first().waitFor();
    assert.equal(await page.evaluate(() => window.__calls.filter(([c]) => c === "accept_handoff").length), 1);
    if (handoff.files) {
      const text = await page.locator("main").innerText();
      assert.ok(text.indexOf("second.png") < text.indexOf("first.png"), "order is preserved");
    } else {
      await page.waitForFunction(() => window.__calls.some(([c, a]) => c === "enable_pdf_drop" && a.enabled));
    }
    await page.getByRole("button", { name: "Settings", exact: true }).click();
    await page.getByRole("checkbox", { name: "Batch completed" }).uncheck();
    assert.equal(await page.evaluate(() => window.__calls.findLast(([c]) => c === "notification_set")[1].preferences.batch), false);
    await page.getByRole("checkbox", { name: "Add" }).waitFor();
    assert.deepEqual(errors, []);
    await context.close();
  }
  console.log("Wirl checks passed.");
} finally {
  await browser?.close();
  server.close();
}
