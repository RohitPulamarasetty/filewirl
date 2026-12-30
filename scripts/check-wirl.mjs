// The Windows/Linux radial window and Studio's hand-off, with IPC doubles.
// Native window placement, shell menus and processing are verified separately;
// these checks establish what the pages do with each native answer.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { soon } from "./ui-wait.mjs";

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
let shot = 0;
const axe = async (page, where) => {
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/wirl-${String(shot++).padStart(2, "0")}.png` });
  const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
  assert.deepEqual(found.map((v) => v.id), [], `${where}: ${JSON.stringify(found.map((v) => v.nodes.map((n) => n.target)))}`);
};

const doubles = ({ handoff, real = 3, loadFails = false, runFails = false, working = false, name = "Ünïcode photo — a very long name that has to wrap inside the hub.png" }) => {
  const slot = (id, title, kind) => ({ id, title, detail: `${title} detail`, operation: kind ? { kind } : null });
  try { localStorage.setItem("filewirl-welcomed-v1", "yes"); } catch {}
  window.__calls = [];
  window.__channels = {};
  let callbacks = 0, pdfPending = false, filesPending = false;
  window.__handoff = handoff;
  window.__wirl = { supported: true, drag: "shift", login: false };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
    transformCallback: () => ++callbacks,
    unregisterCallback: () => {},
    invoke: async (command, args) => {
      window.__calls.push([command, args]);
      if (command === "wirl_load") {
        if (loadFails) throw "The files could not be read.";
        // `real` actions, then blanks, then More tools in the last position, as the native side sends them.
        const all = [slot("image.webp", "WebP", "image"), slot("image.compress", "Compress…", "studio"), slot("image.jpeg", "JPEG", "image"), slot("image.pdf", "Make PDF", "image"), slot("image.resize", "Resize…", "studio")];
        const slots = all.slice(0, real);
        while (slots.length < 5) slots.push(slot("", "", null));
        slots.push(slot("more", "More tools", "more_tools"));
        return { names: [name], count: 1, working, slots };
      }
      if (command === "wirl_run") return runFails ? Promise.reject("The disk is full.") : new Promise((r) => (window.__finish = r));
      if (command === "wirl_reveal") throw "The file is no longer there.";
      if (command === "wirl_subscribe") { window.__channels.page = args.updates; return null; }
      if (command === "wirl_settings_get") return window.__wirl;
      if (command === "wirl_settings_set") return (window.__wirl = { ...window.__wirl, ...args });
      if (command === "subscribe_handoff") { window.__channels.handoff = args.updates; return null; }
      if (command === "accept_handoff") {
        const next = window.__handoff;
        window.__handoff = null;
        pdfPending = !!next?.pdfDocuments;
        filesPending = !!next?.genericFiles;
        window.__admitted = next;
        return next ? { inputs: [], more: false, ...next } : null;
      }
      if (command === "subscribe_image_drop") { window.__channels.images = args.updates; return null; }
      if (command === "subscribe_pdf_drop") { window.__channels.pdf = args.updates; return null; }
      if (command === "subscribe_file_drop") { window.__channels.files = args.updates; return null; }
      if (command === "enable_pdf_drop" && args.enabled && pdfPending) {
        pdfPending = false;
        queueMicrotask(() => window.__channels.pdf.onmessage({ state: "accepted", choice: { documents: window.__admitted.pdfDocuments, rejected: [] } }));
      }
      if (command === "enable_file_drop" && args.enabled && filesPending) {
        filesPending = false;
        queueMicrotask(() => window.__channels.files.onmessage({ state: "accepted", choice: { files: window.__admitted.genericFiles, rejected: [] } }));
      }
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
    // The number keys work without numbers on the wheel, as on a Mac; assistive tools are told of them.
    assert.deepEqual(await page.locator(".seg text").allTextContents(), ["WebP", "Compress…", "JPEG", "More tools"]);
    assert.deepEqual(await items.evaluateAll((l) => l.map((e) => e.getAttribute("aria-keyshortcuts"))), ["1", "2", "3", "4"]);
    await page.keyboard.press("5");
    assert.equal(await page.evaluate(() => window.__calls.some(([c]) => c === "wirl_run" || c === "wirl_open_studio")), false, "no fifth position");
    await page.keyboard.press("2");
    await soon(() => page.evaluate(() => window.__calls.at(-1)), ["wirl_open_studio", { slot: 1 }]);
    await page.keyboard.press("1");
    await page.getByRole("button", { name: "Cancel" }).click();
    await soon(() => page.evaluate(() => window.__calls.at(-1)[0]), "wirl_cancel");
    await page.evaluate(() => window.__finish({ names: ["photo.webp"], made: 1, failures: [], cancelled: false }));
    await page.getByRole("button", { name: "Show in folder" }).waitFor();
    await axe(page, `wirl result ${theme}`);
    await page.keyboard.press("Escape");
    await soon(() => page.evaluate(() => window.__calls.at(-1)[0]), "wirl_close");
    assert.deepEqual(errors, []);
    await context.close();
  }

  // The pointer rests on the name when the wheel opens. A tip there would cover
  // the wheel, so only a name that does not fit has one.
  for (const [name, tip] of [["photo.png", null], [`${"holiday ".repeat(40)}.png`, `${"holiday ".repeat(40)}.png`]]) {
    const context = await browser.newContext({ viewport: { width: 420, height: 420 }, reducedMotion: "reduce" });
    const page = await context.newPage();
    await page.addInitScript(doubles, { name });
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("menuitem", { name: "WebP" }).waitFor();
    assert.equal(await page.locator(".hub .name").getAttribute("title"), null, "no tip before the pointer moves");
    await page.locator(".hub .name").hover();
    assert.equal(await page.locator(".hub .name").getAttribute("title"), tip, `the tip of ${name.slice(0, 12)}`);
    await context.close();
  }

  // The ring divides itself between however many real actions there are, from
  // one (only More tools) to six, with every label visible and none under the hub.
  for (const theme of ["light", "dark"])
    for (const real of [0, 1, 2, 4, 5]) {
      const context = await browser.newContext({ viewport: { width: 420, height: 420 }, deviceScaleFactor: 2, colorScheme: theme, reducedMotion: "reduce" });
      await context.addInitScript(doubles, { handoff: null, real });
      const page = await context.newPage();
      await page.goto(`${base}/wirl.html`);
      await page.getByRole("menuitem", { name: "More tools" }).waitFor();
      const n = real + 1;
      const items = page.getByRole("menuitem");
      assert.equal(await items.count(), n, `${real} actions plus More tools`);
      // The wedges together cover the ring: each spans 360 / n degrees (a lone one is the full ring).
      const spans = await page.locator(".seg .shape").evaluateAll((list) => list.map((p) => p.getBBox().width * p.getBBox().height));
      assert.ok(spans.every((a) => a > 1000), "every wedge has area");
      if (n > 1) {
        // Icon and label are centred together, so their shared box is what is measured.
        const dir = await page.locator(".seg:has(.label)").evaluateAll((list) => list.map((seg) => {
          const svg = seg.ownerSVGElement.getBoundingClientRect(), k = 420 / svg.width;
          const parts = [seg.querySelector(".glyph"), seg.querySelector(".label")].map((e) => e.getBoundingClientRect());
          const left = Math.min(...parts.map((r) => r.left)), right = Math.max(...parts.map((r) => r.right));
          const top = Math.min(...parts.map((r) => r.top)), bottom = Math.max(...parts.map((r) => r.bottom));
          return Math.atan2(((left + right) / 2 - svg.left) * k - 210, 210 - ((top + bottom) / 2 - svg.top) * k) * 180 / Math.PI;
        }));
        dir.forEach((deg, j) => {
          const want = (j * 360) / n, diff = Math.abs((((deg - want) % 360) + 540) % 360 - 180);
          assert.ok(diff < 4, `label ${j} of ${n} sits in the middle of its wedge (${deg.toFixed(1)} vs ${want})`);
        });
      }
      // Every label lies in the band outside the hub (radius 86 units around the centre), never beneath it.
      const radii = await page.locator(".seg .label").evaluateAll((list) => list.map((t) => { const b = t.getBBox(); return Math.hypot(b.x + b.width / 2 - 210, b.y + b.height / 2 - 210); }));
      assert.ok(radii.every((r) => r > 90), `labels must clear the hub: ${radii.map((r) => r.toFixed(0))}`);
      const visible = await page.locator(".seg .label").evaluateAll((list) => list.map((t) => { const r = t.getBoundingClientRect(); const e = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return !!e?.closest(".seg"); }));
      assert.ok(visible.every(Boolean), "no label is covered by the hub");
      // Number keys follow the visible order; the last visible one is More tools.
      await page.keyboard.press(String(n));
      await soon(() => page.evaluate(() => window.__calls.at(-1)[0]), "wirl_open_studio");
      await axe(page, `wirl ring of ${n} ${theme}`);
      await context.close();
    }

  // Files held over the wheel: the native side reports the pointer as fractions
  // of the window, the action under it lights up, and a drop there runs it.
  for (const size of [420, 630]) {
    const context = await browser.newContext({ viewport: { width: size, height: size }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    const page = await context.newPage(), errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("menuitem", { name: "WebP" }).waitFor();
    const say = (message) => page.evaluate((m) => window.__channels.page.onmessage(m), message);
    const last = () => page.evaluate(() => window.__calls.at(-1));
    await say({ event: "rest" });
    assert.equal(await page.locator(".disc").count(), 0, "nothing shows at rest");
    // Dropped before the files were read: the wheel stays up as an ordinary menu.
    await page.evaluate(() => { window.__channels.page.onmessage({ event: "open", held: true }); window.__channels.page.onmessage({ event: "drop", x: 0.5, y: 0.1 }); });
    await page.getByRole("button", { name: "Close" }).waitFor();
    await soon(async () => (await last())[0], "wirl_load", "an early drop chooses nothing");
    await say({ event: "open", held: true });
    await page.getByText("Drop on an action").waitFor();
    await page.getByRole("menuitem", { name: "WebP" }).waitFor(); // the files are read
    // Four actions: top, right, bottom, left.
    for (const [x, y, name] of [[0.5, 0.12, "WebP"], [0.88, 0.5, "Compress…"], [0.5, 0.88, "JPEG"], [0.12, 0.5, "More tools"]]) {
      await say({ event: "over", x, y });
      await soon(() => page.locator(".seg.over").evaluateAll((l) => l.map((e) => e.getAttribute("aria-label"))), [name]);
    }
    await axe(page, `wirl held ${size}`);
    for (const [x, y] of [[0.5, 0.5], [0.56, 0.6], [0.01, 0.01]]) {
      await say({ event: "over", x, y });
      assert.equal(await page.locator(".seg.over").count(), 0, `nothing at ${x}, ${y}`);
    }
    await say({ event: "over", x: 0.5, y: 0.12 });
    await say({ event: "leave" });
    assert.equal(await page.locator(".seg.over").count(), 0, "leaving clears it");
    // The page last saw the mouse in an earlier drag. Only the files' place counts now.
    const old = await page.locator(".seg").nth(1).boundingBox();
    await page.mouse.move(old.x + old.width / 2, old.y + old.height / 2);
    await say({ event: "over", x: 0.5, y: 0.5 });
    assert.deepEqual(await page.locator(".seg").evaluateAll((l) => l.filter((e) => e.matches(":hover, .over")).map((e) => e.getAttribute("aria-label"))), [], "an old mouse position lights nothing");
    await say({ event: "drop", x: 0.5, y: 0.5 });
    await soon(async () => (await last())[0], "wirl_close", "the middle does nothing");
    await say({ event: "open", held: true });
    await page.getByText("Drop on an action").waitFor();
    await page.getByRole("menuitem", { name: "WebP" }).waitFor(); // the files are read
    await say({ event: "drop", x: 0.88, y: 0.5 });
    await soon(last, ["wirl_open_studio", { slot: 1 }]);
    await say({ event: "open", held: true });
    await page.getByText("Drop on an action").waitFor();
    await page.getByRole("menuitem", { name: "WebP" }).waitFor(); // the files are read
    await say({ event: "drop", x: 0.5, y: 0.12 });
    await page.getByRole("button", { name: "Cancel" }).waitFor();
    await soon(async () => { const run = await last(); return [run[0], run[1]?.slot]; }, ["wirl_run", 0]);
    assert.deepEqual(errors, []);
    await context.close();
  }

  // When an action fails the ring comes back with the reason, and the keyboard still works.
  {
    const context = await browser.newContext({ viewport: { width: 420, height: 420 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null, runFails: true });
    const page = await context.newPage(), errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("menuitem", { name: "WebP" }).waitFor();
    await page.keyboard.press("1");
    await page.getByRole("alert").filter({ hasText: "The disk is full." }).waitFor();
    assert.equal(await page.getByRole("menuitem").count(), 4, "ring is back after a failure");
    assert.equal(await page.evaluate(() => document.activeElement.getAttribute("aria-label")), "WebP", "focus returns to the action that failed");
    await page.keyboard.press("Escape");
    await soon(() => page.evaluate(() => window.__calls.at(-1)[0]), "wirl_close");
    assert.deepEqual(errors, []);
    await context.close();
  }
  // Unreadable files: the page says so and still offers Studio.
  {
    const context = await browser.newContext({ viewport: { width: 420, height: 420 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null, loadFails: true });
    const page = await context.newPage();
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("alert").filter({ hasText: "The files could not be read." }).waitFor();
    await page.getByRole("menuitem", { name: "More tools" }).waitFor();
    await page.getByText("Files not read").waitFor();
    await axe(page, "wirl unreadable");
    await context.close();
  }
  // A cancelled run says Stopped and keeps what finished; Hide leaves the run going.
  {
    const context = await browser.newContext({ viewport: { width: 420, height: 420 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    const page = await context.newPage();
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("menuitem", { name: "WebP" }).waitFor();
    await page.keyboard.press("1");
    await page.getByRole("button", { name: "Hide" }).click();
    await soon(() => page.evaluate(() => window.__calls.at(-1)[0]), "wirl_close");
    await page.evaluate(() => window.__finish({ names: ["a.webp"], made: 1, failures: [], cancelled: true }));
    await page.getByText("Stopped. 1 ready.").waitFor();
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
    await page.getByRole("button", { name: "Wirl and startup", exact: true }).click();
    await page.getByRole("checkbox", { name: "Batch completed" }).uncheck();
    await soon(() => page.evaluate(() => window.__calls.findLast(([c]) => c === "notification_set")?.[1].preferences.batch), false);
    await page.getByRole("checkbox", { name: "Add" }).waitFor();
    assert.deepEqual(errors, []);
    await context.close();
  }
  // Every settings row leaves its description room, and its controls stay inside the card.
  for (const width of [820, 1160, 1540]) {
    const context = await browser.newContext({ viewport: { width, height: 836 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    const page = await context.newPage();
    await page.goto(base);
    await page.getByRole("button", { name: "Settings", exact: true }).click();
    for (const tab of await page.locator(".settings-tab").all()) {
      await tab.click();
      const name = (await tab.innerText()).trim();
      const cramped = await page.locator(".pref-row:visible").evaluateAll((rows) => rows.flatMap((row) => {
        const text = row.querySelector("p"), box = row.getBoundingClientRect();
        const problems = [];
        if (text && text.textContent.length > 40 && text.getBoundingClientRect().width < 220) problems.push(`${row.innerText.slice(0, 30)}: text ${Math.round(text.getBoundingClientRect().width)}px`);
        for (const child of row.children) if (child.getBoundingClientRect().right > box.right + 1) problems.push(`${row.innerText.slice(0, 30)}: overflows`);
        return problems;
      }));
      assert.deepEqual(cramped, [], `${name} at ${width}px`);
      if (process.env.FILEWIRL_SHOTS && /Appearance|Wirl/.test(name)) {
        await page.waitForTimeout(500); // the panel fades in
        await page.screenshot({ path: `${process.env.FILEWIRL_SHOTS}/settings-${name.split(" ")[0]}-${width}.png` });
      }
    }
    await context.close();
  }
  // When Wirl opens: Settings and the welcome save the same choices, and a
  // refusal leaves the old one showing.
  {
    const context = await browser.newContext({ viewport: { width: 1160, height: 836 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    await context.addInitScript(() => localStorage.removeItem("filewirl-welcomed-v1"));
    const page = await context.newPage();
    const saved = () => page.evaluate(() => window.__calls.filter(([c]) => c === "wirl_settings_set").map(([, a]) => a));
    await page.goto(base);
    const welcome = page.getByRole("dialog", { name: "Welcome to Filewirl" });
    assert.equal(await welcome.getByRole("checkbox", { name: /Hold Shift while dragging/ }).isChecked(), true);
    await axe(page, "welcome with Wirl");
    await welcome.getByRole("button", { name: "Get started" }).click();
    await soon(saved, [{ drag: "shift", login: true }]);
    await page.getByRole("button", { name: "Settings", exact: true }).click();
    await page.locator(".settings-tab").filter({ hasText: "Wirl" }).click();
    const drag = page.getByRole("radiogroup", { name: "Open Wirl when I drag files" });
    await drag.getByText("Automatic").click();
    await page.getByText("Wirl opens for every file drag").waitFor();
    await page.getByRole("checkbox", { name: "Start" }).uncheck();
    await page.waitForFunction(() => window.__wirl.login === false);
    assert.deepEqual((await saved()).slice(1), [{ drag: "automatic" }, { login: false }]);
    await axe(page, "Wirl settings");
    await context.close();
  }
  // A PDF and a spreadsheet dropped together on an image page: the PDF page
  // opens and says that the other file is there too.
  {
    const context = await browser.newContext({ viewport: { width: 1160, height: 780 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    await context.addInitScript(() => localStorage.setItem("filewirl-sidebar", "compact"));
    const page = await context.newPage();
    await page.goto(base);
    await page.waitForFunction(() => window.__channels.images);
    await page.locator(".rail").getByRole("button", { name: "Images", exact: true }).click();
    const item = page.locator(".rail.compact").getByRole("button", { name: "Images", exact: true });
    assert.equal(await item.getAttribute("title"), null, "the rail has its own tooltip; a title would show a second one");
    const drop = (update) => page.evaluate((u) => window.__channels.images.onmessage(u), update);
    await drop({ state: "hover", count: 2 });
    await page.getByRole("region", { name: "File drop" }).getByText(/^Images, PDFs and other files/).waitFor();
    await drop({ state: "pdfs", count: 1, others: 1, skipped: [] });
    await page.getByRole("heading", { name: "PDF tools", exact: true, level: 1 }).waitFor();
    const note = page.getByRole("status").filter({ hasText: "1 other file from the same selection is ready in the file tools." });
    await note.waitFor();
    if (process.env.FILEWIRL_SHOTS) await page.screenshot({ path: `${process.env.FILEWIRL_SHOTS}/pdf-other-file.png` });
    await note.getByRole("button", { name: "Open file" }).click();
    await note.waitFor({ state: "hidden" });
    await context.close();
  }
  // More tools opens the selected category or the grouped workspace. Picking
  // a tool keeps the native input, including PDF tools in the Files workspace.
  const pdf = { id: "report", name: "Report.pdf", info: { pages: 1, bytes: 2048, sizes: [[595, 842, 0]] } };
  const sheet = { id: "table", name: "Table.csv", report: { family: "spreadsheet", format: "csv", bytes: 32, details: [], items: [] } };
  const pdfGeneric = { id: "report-generic", name: pdf.name, report: { family: "pdf", format: "pdf", bytes: 2048, details: [], items: [] } };
  const input = (name, category, format) => ({ name, category, format });
  const pdfInput = input(pdf.name, "pdf", "pdf");
  const sheetInput = input(sheet.name, "spreadsheets", "csv");
  const photo = file("photo", "First image.png");
  const imageInput = input(photo.name, "images", "png");
  const pdfHandoff = { tool: null, files: [], pdfs: 1, others: 0, skipped: [], inputs: [pdfInput], pdfDocuments: [pdf], genericFiles: [pdfGeneric] };
  for (const [handoff, heading, tool] of [
    [pdfHandoff, "PDF tools", "Split PDF"],
    [{ ...pdfHandoff, others: 1, inputs: [sheetInput, pdfInput], genericFiles: [sheet, pdfGeneric] }, "Opened files", "Split PDF"],
    [{ tool: null, files: [photo], pdfs: 0, others: 0, skipped: [], inputs: [imageInput] }, "Images", "Resize images"],
    [{ tool: null, files: [], pdfs: 0, others: 1, skipped: [], inputs: [sheetInput], genericFiles: [sheet] }, "Spreadsheets", "Convert spreadsheets"],
  ]) {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    await context.addInitScript(doubles, { handoff });
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(base);
    await page.waitForFunction(() => window.__channels.handoff);
    await page.evaluate(() => window.__channels.handoff.onmessage(null));
    await page.getByRole("heading", { name: heading, exact: true, level: 1 }).waitFor();
    if (heading === "Opened files") {
      const names = await page.locator(".opened-file-group li").allTextContents();
      assert.deepEqual(names, [sheet.name, pdf.name]);
      await page.getByRole("button", { name: "View PDF tools" }).click();
    }
    const categoryName = handoff.pdfs ? "Selected PDFs" : handoff.others ? "Selected files" : "";
    if (categoryName) {
      await page.locator(".selection-summary:visible").click();
      await page.getByRole("list", { name: categoryName }).getByText(handoff.pdfs ? pdf.name : sheet.name, { exact: true }).waitFor();
    }
    const catalog = page.getByRole("region", { name: "Available tools" });
    await catalog.getByRole("button", { name: tool, exact: true }).first().click();
    await page.getByRole("heading", { name: tool, exact: true, level: 1 }).waitFor();
    await page.getByText(handoff.pdfs ? pdf.name : handoff.others ? sheet.name : photo.name, { exact: true }).first().waitFor();
    assert.equal(await page.evaluate(() => window.__calls.some(([command]) => /^choose_|^run_|^save_pdf/.test(command))), false);
    if (handoff.pdfs) {
      // The packaged-app test (test-desktop-ui.py) finds the open tool this way.
      assert.ok(await page.evaluate((name) => [...document.querySelectorAll(".pdf-tool-view")]
        .some((e) => [...e.children].some((c) => c.offsetParent) && e.textContent.includes(name)), pdf.name));
      await page.getByTitle("All PDF tools").click();
      await catalog.getByRole("button", { name: "Extract PDF text", exact: true }).first().click();
      await page.getByRole("heading", { name: "Extract PDF text", exact: true, level: 1 }).waitFor();
      await page.getByText(pdf.name, { exact: true }).filter({ visible: true }).first().waitFor();
    }
    if (heading === "Images") {
      await page.evaluate((next) => {
        window.__handoff = next;
        window.__channels.handoff.onmessage(null);
      }, pdfHandoff);
      await page.getByRole("heading", { name: "PDF tools", exact: true, level: 1 }).waitFor();
      await page.locator(".selection-summary:visible").getByText(pdf.name, { exact: true }).waitFor();
      assert.equal(await page.getByText(photo.name, { exact: true }).filter({ visible: true }).count(), 0);
    }
    assert.deepEqual(errors, []);
    await context.close();
  }
  {
    // A new selection made during an action: the wheel says so and can cancel.
    const context = await browser.newContext({ viewport: { width: 420, height: 420 } });
    await context.addInitScript(doubles, { handoff: null, working: true });
    const page = await context.newPage();
    await page.goto(`${base}/wirl.html`);
    await page.getByText("Your new files open next.", { exact: true }).waitFor();
    assert.equal(await page.getByRole("menuitem").count(), 0, "no action can start while one runs");
    await page.getByRole("button", { name: "Cancel", exact: true }).click();
    await soon(() => page.evaluate(() => window.__calls.some(([c]) => c === "wirl_cancel")), true);
    await context.close();
  }
  {
    // A single long encode reports a percentage, not "501 of 1000".
    const context = await browser.newContext({ viewport: { width: 420, height: 420 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    const page = await context.newPage();
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("menuitem", { name: "WebP" }).click();
    await page.waitForFunction(() => window.__calls.some(([c]) => c === "wirl_run"));
    const report = (completed, total) =>
      page.evaluate(([completed, total]) => window.__calls.find(([c]) => c === "wirl_run")[1].progress.onmessage({ completed, total }), [completed, total]);
    await report(50, 0);
    await page.getByRole("status").getByText("WebP · 50%", { exact: true }).waitFor();
    await report(3, 3);
    await page.getByRole("status").getByText("WebP · 3 of 3", { exact: true }).waitFor();
    await context.close();
  }
  {
    const context = await browser.newContext({ viewport: { width: 420, height: 420 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    const page = await context.newPage();
    const ran = () => page.waitForFunction(() => window.__calls.some(([c]) => c === "wirl_run"));
    const done = { names: ["photo.webp"], made: 1, failures: [], notices: [], cancelled: false };

    // Files that waited replace the wheel before the older action answers.
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("menuitem", { name: "WebP" }).click();
    await ran();
    await page.evaluate(() => window.__channels.page.onmessage({ event: "open", held: false }));
    await page.getByRole("menuitem", { name: "WebP" }).waitFor();
    await page.evaluate((d) => window.__finish(d), done);
    await page.waitForTimeout(100);
    assert(await page.getByRole("menuitem", { name: "WebP" }).isVisible(), "the new wheel stays");
    assert.equal(await page.getByRole("button", { name: "Show in folder" }).count(), 0);

    // A result that can no longer be shown says so.
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("menuitem", { name: "WebP" }).click();
    await ran();
    await page.evaluate((d) => window.__finish(d), done);
    await page.getByRole("button", { name: "Show in folder" }).click();
    await page.getByRole("alert").getByText("The file is no longer there.").waitFor();

    // What was left out is said, without a tick.
    await page.goto(`${base}/wirl.html`);
    await page.getByRole("menuitem", { name: "WebP" }).click();
    await ran();
    await page.evaluate((d) => window.__finish(d), { ...done, notices: ["2 links were skipped.", "Another."] });
    await page.getByText("2 links were skipped. And 1 more.").waitFor();
    assert.equal(await page.locator("svg.tick").count(), 0);
    await axe(page, "left out");
    await context.close();
  }
  for (const limited of [false, true]) {
    // Wayland hides most drags, so there the gesture is not promised.
    const context = await browser.newContext({ viewport: { width: 1200, height: 900 }, reducedMotion: "reduce" });
    await context.addInitScript(doubles, { handoff: null });
    await context.addInitScript((limited) => { window.__wirl.limited = limited; }, limited);
    const page = await context.newPage();
    await page.goto(base);
    await page.getByRole("button", { name: "Settings", exact: true }).first().click();
    await page.locator(".settings-tab").filter({ hasText: "Wirl" }).click();
    await page.getByRole("radiogroup", { name: "Open Wirl when I drag files" }).waitFor();
    assert.equal(await page.getByText("This desktop runs on Wayland").count(), limited ? 1 : 0);
    await context.close();
  }
  console.log("Wirl checks passed.");
} finally {
  await browser?.close();
  server.close();
}
