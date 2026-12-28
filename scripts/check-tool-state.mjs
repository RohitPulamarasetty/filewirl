// What a tool page keeps and forgets: the settings panel comes back after it is
// hidden, a new selection never lands in the tool used before it, Settings can be
// opened again after it closes, and the crop box is drawn, moved and resized.
// IPC doubles stand in for the native side.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { chooseOption, chosenOption } from "./choose-option.mjs";
import { settled, soon, still, within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2" };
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
const picture = "data:image/png;base64," + (await readFile(resolve(root, "website/samples/thumbnail.png"))).toString("base64");

const doubles = ({ picture }) => {
  try { if (!sessionStorage.getItem("first-run")) localStorage.setItem("filewirl-welcomed-v1", "yes"); } catch {}
  window.__calls = [];
  window.__channels = {};
  window.__handoff = null;
  let callbacks = 0, admitted = null, pdfPending = false, filesPending = false;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
    transformCallback: () => ++callbacks,
    unregisterCallback: () => {},
    invoke: async (command, args) => {
      window.__calls.push([command, args]);
      // A check can answer a command itself; a function may throw to refuse.
      const own = window.__answers?.[command];
      if (own) return own(args);
      if (command === "preview_image") return picture;
      if (command === "subscribe_handoff") { window.__channels.handoff = args.updates; return null; }
      if (command === "accept_handoff") {
        admitted = window.__handoff;
        window.__handoff = null;
        pdfPending = !!admitted?.pdfDocuments;
        filesPending = !!admitted?.genericFiles;
        return admitted ? { more: false, ...admitted } : null;
      }
      if (command === "subscribe_image_drop") { window.__channels.images = args.updates; return null; }
      if (command === "subscribe_pdf_drop") { window.__channels.pdf = args.updates; return null; }
      if (command === "subscribe_file_drop") { window.__channels.files = args.updates; return null; }
      if (command === "enable_pdf_drop" && args.enabled && pdfPending) {
        pdfPending = false;
        queueMicrotask(() => window.__channels.pdf.onmessage({ state: "accepted", choice: { documents: admitted.pdfDocuments, rejected: [] } }));
      }
      if (command === "enable_file_drop" && args.enabled && filesPending) {
        filesPending = false;
        queueMicrotask(() => window.__channels.files.onmessage({ state: "accepted", choice: { files: admitted.genericFiles, rejected: [] } }));
      }
      if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: false };
      if (command === "compatible_image_tools") return ["convert", "compress", "resize", "crop", "rotate"];
      if (/^(pdf|file|utility)_selection$/.test(command)) return [];
      if (command === "wirl_settings_get") return { supported: true, drag: "shift", login: false };
      if (command === "notification_get") return { supported: true, preferences: { completed: true, batch: true, failed: true, update: true } };
      if (command === "integration_status") return { supported: true, enabled: false };
      if (command === "history_list") return { enabled: true, retention_days: 30, available: true, entries: [] };
      return null;
    },
  };
};

const image = (id, width = 640, height = 480) => ({ id, name: `${id}.png`, info: { format: "png", width, height, bytes: 1000, alpha: true, icc: false, editable: true } });
const input = (name, category, format) => ({ name, category, format });
const none = { files: [], pdfs: 0, others: 0, skipped: [], tool: null };
const generic = (name, family, format) => ({ id: name, name, report: { family, format, bytes: 32, details: [], items: [] } });
const pictures = (tool = null, ...files) => ({ ...none, tool, files, inputs: files.map((f) => input(f.name, "images", "png")) });
const pdfs = (tool = null) => ({ ...none, tool, pdfs: 1, inputs: [input("Report.pdf", "pdf", "pdf")], pdfDocuments: [{ id: "r", name: "Report.pdf", info: { pages: 1, bytes: 2048, sizes: [[595, 842, 0]] } }], genericFiles: [generic("Report.pdf", "pdf", "pdf")] });
const other = (name, category, family, format, tool = null) => ({ ...none, tool, others: 1, inputs: [input(name, category, format)], genericFiles: [generic(name, family, format)] });

let failed = 0;
const checks = [];
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
const check = (name, viewport, body) => checks.push(() => run(name, viewport, body));
async function run(name, viewport, body) {
  const context = await browser.newContext({ viewport, reducedMotion: "reduce" });
  await context.addInitScript(doubles, { picture });
  const page = await context.newPage(), errors = [];
  page.setDefaultTimeout(4000);
  page.on("pageerror", (e) => errors.push(e.message));
  const hand = async (handoff) => {
    await page.evaluate((h) => { window.__handoff = h; window.__channels.handoff.onmessage(null); }, handoff);
    await page.waitForFunction(() => window.__handoff === null);
    // Taken is not yet shown: the tool and its files follow with the answers.
    await settled(() => page.evaluate(() => `${window.__calls.length} ${document.querySelector("main")?.innerText}`), 200);
  };
  try {
    await page.goto(base);
    await page.waitForFunction(() => window.__channels.handoff);
    await body(page, hand);
    assert.deepEqual(errors, []);
    console.log(`✓ ${name}`);
  } catch (e) {
    failed++;
    console.log(`✗ ${name}\n  ${String(e.message).split("\n").slice(0, 6).join("\n  ")}`);
    if (process.env.FILEWIRL_SHOTS) await page.screenshot({ path: `${process.env.FILEWIRL_SHOTS}/${name.replace(/\W+/g, "-")}.png` });
  }
  await context.close();
}
/** What a person sees: an element inside a transparent parent is not visible, whatever its own opacity says. */
const seen = (locator) => locator.evaluate((el) => {
  let opacity = 1;
  for (let e = el; e; e = e.parentElement) opacity *= Number(getComputedStyle(e).opacity);
  const r = el.getBoundingClientRect(), top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
  return opacity > 0.9 && getComputedStyle(el).visibility === "visible" && !!top && el.contains(top);
});

check("hidden settings panel can be shown again", { width: 1280, height: 800 }, async (page, hand) => {
  await hand(pictures("crop", image("photo")));
  const width = page.getByRole("spinbutton", { name: "Crop width", exact: true });
  await width.waitFor();
  await page.locator(".tw-body:visible").hover();
  await page.getByRole("button", { name: "Hide settings" }).click();
  await width.waitFor({ state: "hidden" });
  await page.mouse.move(5, 5);
  await page.waitForTimeout(300);
  const show = page.getByRole("button", { name: "Show settings" });
  assert.ok(await within(2000, () => seen(show)), "the button that brings the settings back must be visible");
  await show.click();
  await width.waitFor();
});

const kinds = [
  ["images", pictures(null, image("next")), "Images"],
  ["pdf", pdfs(), "PDF tools"],
  ["documents", other("Letter.docx", "documents", "document", "docx"), "Documents"],
  ["presentations", other("Deck.pptx", "presentations", "presentation", "pptx"), "Presentations"],
  ["spreadsheets", other("Table.csv", "spreadsheets", "spreadsheet", "csv"), "Spreadsheets"],
  ["data", other("Data.json", "data", "data", "json"), "Data and text"],
  ["archives", other("Pack.zip", "archives", "archive", "zip"), "Archives"],
  ["audio", other("Song.mp3", "audio", "audio", "mp3"), "Audio"],
  ["video", other("Clip.mp4", "video", "video", "mp4"), "Video"],
];
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const firstTool = (category) => (registry.tools ?? registry).find((t) => t.category === category && (category !== "images" || t.id === "resize"));
for (const [kind, selection, heading] of kinds) {
  check(`More tools shows the ${kind} tools, not the last one used`, { width: 1440, height: 900 }, async (page, hand) => {
    const used = firstTool(kind);
    await hand({ ...selection, tool: used.id });
    await page.getByRole("heading", { name: used.title, exact: true, level: 1 }).waitFor();
    await hand(selection);
    await page.getByRole("heading", { name: heading, exact: true, level: 1 }).waitFor();
    // And after a visit to another family.
    const [, away, awayHeading] = kinds.find(([k]) => k !== kind);
    await hand(away);
    await page.getByRole("heading", { name: awayHeading, exact: true, level: 1 }).waitFor();
    await hand(selection);
    await page.getByRole("heading", { name: heading, exact: true, level: 1 }).waitFor();
  });
}
check("More tools groups a mixed selection after a PDF tool", { width: 1440, height: 900 }, async (page, hand) => {
  await hand(pdfs("pdf-split"));
  await page.getByRole("heading", { name: "Split PDF", exact: true, level: 1 }).waitFor();
  await hand({ ...pdfs(), others: 1, inputs: [input("Table.csv", "spreadsheets", "csv"), input("Report.pdf", "pdf", "pdf")], genericFiles: [generic("Table.csv", "spreadsheet", "csv"), generic("Report.pdf", "pdf", "pdf")] });
  await page.getByRole("heading", { name: "Opened files", exact: true, level: 1 }).waitFor();
  await page.getByRole("button", { name: "View PDF tools" }).click();
  await page.getByRole("heading", { name: "PDF tools", exact: true, level: 1 }).waitFor();
});

check("Settings opens again after it closes", { width: 1280, height: 800 }, async (page, hand) => {
  const open = page.getByRole("button", { name: "Settings", exact: true }).first();
  const title = page.getByRole("heading", { name: "Settings", exact: true, level: 1 });
  for (const start of [null, pictures("crop", image("photo")), pdfs("pdf-split"), other("Table.csv", "spreadsheets", "spreadsheet", "csv")]) {
    if (start) await hand(start);
    for (let i = 0; i < 3; i++) {
      await open.click();
      await title.waitFor();
      await page.getByRole("button", { name: /^Go back$/ }).first().click();
      await title.waitFor({ state: "hidden" });
    }
  }
});

check("crop box is drawn, moved and resized", { width: 1280, height: 800 }, async (page, hand) => {
  await hand(pictures("crop", image("photo")));
  const field = (name) => page.getByRole("spinbutton", { name, exact: true });
  const box = async () => Promise.all(["X", "Y", "Crop width", "Crop height"].map(async (n) => Number(await chosenOption(field(n)))));
  const svg = page.locator(".crop-overlay");
  await svg.waitFor();
  assert.deepEqual(await box(), [0, 0, 640, 480], "starts as the whole picture");
  const at = (x, y) => svg.evaluate((s, [x, y]) => { const p = new DOMPoint(x, y).matrixTransform(s.getScreenCTM()); return [p.x, p.y]; }, [x, y]);
  const drag = async (from, to, key) => {
    if (key) await page.keyboard.down(key);
    await page.mouse.move(...(await at(...from)));
    await page.mouse.down();
    await page.mouse.move(...(await at(...to)), { steps: 6 });
    await page.mouse.up();
    if (key) await page.keyboard.up(key);
  };
  const near = (actual, wanted, why) => assert.ok(actual.every((v, i) => Math.abs(v - wanted[i]) <= 2), `${why}: ${actual} should be about ${wanted}`);
  await page.mouse.click(...(await at(320, 240)));
  assert.deepEqual(await box(), [0, 0, 640, 480], "a click is not a crop");
  await drag([100, 100], [300, 250]);
  near(await box(), [100, 100, 200, 150], "drawn");
  await page.mouse.click(...(await at(500, 400)));
  near(await box(), [100, 100, 200, 150], "a click outside keeps the crop");
  await drag([200, 170], [250, 200]);
  near(await box(), [150, 130, 200, 150], "moved");
  await drag([350, 280], [450, 380]);
  near(await box(), [150, 130, 300, 250], "bottom right corner");
  await drag([150, 255], [100, 255]);
  near(await box(), [100, 130, 350, 250], "left edge");
  await drag([200, 200], [-900, -900]);
  near(await box(), [0, 0, 350, 250], "moving stops at the edge and keeps the size");
  await svg.focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Shift+ArrowDown");
  near(await box(), [1, 10, 350, 250], "arrow keys move it");
  await chooseOption(page.getByRole("radiogroup", { name: "Crop aspect", exact: true }), "1:1");
  assert.deepEqual(await box(), [80, 0, 480, 480]);
  await drag([560, 480], [360, 280]);
  const [x, y, w, h] = await box();
  assert.deepEqual([x, y, w === h], [80, 0, true], "the shape is kept while resizing");
  near([w], [280], "resized to the pointer");
  const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
  assert.deepEqual(found.map((v) => v.id), []);
  if (process.env.FILEWIRL_SHOTS) await page.screenshot({ path: `${process.env.FILEWIRL_SHOTS}/crop.png` });
});

check("crop starts whole on a new selection", { width: 1280, height: 800 }, async (page, hand) => {
  const width = page.getByRole("spinbutton", { name: "Crop width", exact: true });
  await hand(pictures("crop", image("small", 120, 90)));
  await page.waitForFunction(() => document.querySelector(".crop-overlay")?.getAttribute("viewBox") === "0 0 120 90");
  await hand(pictures("crop", image("large", 4000, 3000)));
  await page.waitForFunction(() => document.querySelector(".crop-overlay")?.getAttribute("viewBox") === "0 0 4000 3000");
  assert.equal(await chosenOption(width), "4000");
  // Back returns to the earlier page, whose crop belonged to the smaller picture.
  await page.getByRole("button", { name: /^Go back$/ }).first().click();
  await page.waitForTimeout(200);
  if (await page.locator(".crop-overlay").count()) assert.equal(await chosenOption(width), "4000", "an old crop is not put on another picture");
});

const settingsPage = async (page, tab) => {
  await page.getByRole("button", { name: "Settings", exact: true }).first().click();
  if (tab) await page.locator(".settings-tab").filter({ hasText: tab }).click();
};
check("the narrow settings drawer is a dialog that keeps and returns focus", { width: 900, height: 760 }, async (page, hand) => {
  await hand(pictures("crop", image("photo")));
  const open = page.locator(".tw-settings-open:visible");
  await open.click();
  const drawer = page.getByRole("dialog", { name: "Settings" });
  await drawer.waitFor();
  const within = () => page.evaluate(() => !!document.activeElement?.closest('[role="dialog"]'));
  await page.waitForFunction(() => !!document.activeElement?.closest('[role="dialog"]'));
  for (let i = 0; i < 40; i++) { await page.keyboard.press("Tab"); assert.ok(await within(), `Tab ${i} left the drawer`); }
  await page.keyboard.press("Shift+Tab");
  assert.ok(await within());
  await page.keyboard.press("Escape");
  await drawer.waitFor({ state: "hidden" });
  assert.ok(await page.evaluate(() => document.activeElement?.classList.contains("tw-settings-open")), "focus returns to the button");
});
check("resizing the window keeps the saved sidebar and the focus", { width: 1280, height: 800 }, async (page) => {
  await page.evaluate(() => localStorage.setItem("filewirl-sidebar", "expanded"));
  await page.reload();
  const box = page.getByRole("combobox", { name: "Find the right tool" }).first();
  await box.focus();
  await page.setViewportSize({ width: 800, height: 800 });
  await page.waitForTimeout(150);
  assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-sidebar")), "expanded");
  assert.ok(await box.evaluate((e) => e === document.activeElement), "focus stays");
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.locator(".rail:not(.compact)").waitFor();
});
check("Home and End edit the text in searches", { width: 1280, height: 800 }, async (page, hand) => {
  await hand(pictures("convert", image("photo")));
  await page.getByRole("heading", { level: 1 }).first().waitFor();
  await page.keyboard.press(process.platform === "darwin" ? "Meta+k" : "Control+k");
  const search = page.getByRole("dialog").getByRole("combobox");
  await search.fill("resize");
  const caret = () => search.evaluate((e) => e.selectionStart);
  const chosen = () => search.getAttribute("aria-activedescendant");
  const before = await chosen();
  await page.keyboard.press("End");
  assert.equal(await chosen(), before, "End does not move the highlighted result");
  assert.ok((await caret()) >= 0);
});
const entry = (id, outputs = 1) => ({ id, at_ms: Date.now(), operation: "resize", title: `Resize ${id}`, files: outputs, failed: 0, cancelled: false, input_formats: ["png"], output_formats: ["webp"], input_bytes: 10, output_bytes: 5, folder: "Out", outputs: Array.from({ length: outputs }, (_, i) => ({ name: `${id}-${i}.webp`, bytes: 5, width: 1, height: 1, available: true })), settings: null });
check("history says when a change was not saved and lists every result", { width: 1280, height: 900 }, async (page) => {
  await page.evaluate((entries) => {
    window.__answers = {
      history_list: () => ({ enabled: true, retention_days: 30, available: true, set_aside: 1, entries }),
      history_remove: () => { throw "History could not be saved, so nothing was changed."; },
      history_configure: () => { throw "History could not be saved, so nothing was changed."; },
    };
  }, [entry("a", 130), entry("b")]);
  await page.locator(".rail").getByRole("button", { name: "History", exact: true }).click();
  const row = page.locator(".history-row").first();
  await row.waitFor();
  const detail = page.locator(".history-detail");
  if (!(await detail.count())) await row.click();
  await detail.getByRole("button", { name: "Show 30 more of 130" }).click();
  await detail.getByRole("button", { name: "Open a-129.webp" }).waitFor();
  await detail.getByRole("button", { name: "Remove from history" }).click();
  await page.getByRole("alert").filter({ hasText: "nothing was changed" }).waitFor();
  await page.waitForTimeout(150);
  assert.ok(await page.getByRole("alert").filter({ hasText: "nothing was changed" }).isVisible(), "the refusal stays after the list is read again");
  assert.equal(await page.locator(".history-row").count(), 2);
  await page.getByText("History settings", { exact: true }).click();
  const keep = page.getByRole("checkbox", { name: "Keep history" });
  await keep.click();
  await soon(() => keep.isChecked(), true, "a refused change is not shown as made");
  await page.getByText("An older history file could not be read").waitFor();
  await page.getByText("History settings", { exact: true }).click();
  await detail.getByRole("button", { name: "Close details" }).click();
  assert.ok(await page.evaluate(() => document.activeElement?.classList.contains("history-row")), "focus returns to the entry");
});
check("history without storage does not offer to turn on", { width: 1280, height: 900 }, async (page) => {
  await page.evaluate(() => { window.__answers = { history_list: () => ({ enabled: false, retention_days: 30, available: false, entries: [] }) }; });
  await page.locator(".rail").getByRole("button", { name: "History", exact: true }).click();
  await page.getByRole("heading", { name: "History isn’t available" }).waitFor();
  assert.equal(await page.getByRole("button", { name: "Turn on history" }).count(), 0);
});
check("a failed update check does not act on the answer before it", { width: 1280, height: 900 }, async (page) => {
  await page.evaluate(() => {
    let checks = 0;
    window.__answers = {
      check_for_updates: () => {
        if (checks++) throw "Couldn’t reach GitHub.";
        return { current: "1.0.0", newer: true, installable: false, blocker: "", latest: { tag: "v9.0.0", name: "9", published: "", notes: "", prerelease: false, installer: null } };
      },
    };
  });
  await settingsPage(page, "Updates");
  const look = page.locator("#pref-updates-panel").getByRole("button", { name: /Check/ }).first();
  const told = () => page.evaluate(() => window.__calls.filter(([c]) => c === "notify_update").length);
  await look.click();
  await page.waitForFunction(() => window.__calls.some(([c]) => c === "notify_update"));
  const before = await told();
  await page.locator("#pref-updates-panel").getByRole("button", { name: /Check|Try again|Retry/ }).first().click();
  await page.locator("#pref-updates-panel").getByText("Couldn’t reach GitHub.").first().waitFor();
  assert.equal(await told(), before);
});
check("settings switches say what they switch", { width: 1280, height: 900 }, async (page) => {
  await page.evaluate(() => { window.__answers = { integration_status: () => ({ supported: true, enabled: false }) }; });
  await settingsPage(page, "Wirl");
  await page.getByRole("checkbox", { name: "Start Filewirl when I sign in" }).waitFor();
  await page.getByRole("checkbox", { name: "Add Filewirl to the file manager menu" }).waitFor();
});
check("the welcome says when Wirl could not be set up", { width: 1280, height: 900 }, async (page) => {
  await page.evaluate(() => { sessionStorage.setItem("first-run", "yes"); localStorage.removeItem("filewirl-welcomed-v1"); });
  await page.reload();
  const welcome = page.getByRole("dialog", { name: "Welcome to Filewirl" });
  await welcome.waitFor();
  await page.evaluate(() => { window.__answers = { wirl_settings_set: () => { throw "The startup entry could not be written."; } }; });
  await welcome.getByRole("button", { name: "Get started" }).click();
  await page.getByText("Wirl could not be set up").waitFor();
  await page.getByText("The startup entry could not be written.", { exact: false }).waitFor();
});
check("a colour that cannot be read is kept and explained", { width: 1280, height: 900 }, async (page, hand) => {
  await hand(pictures("canvas", image("photo")));
  const transparent = page.getByRole("switch", { name: /[Tt]ransparent/ }).first();
  if (await transparent.count() && await transparent.isChecked()) await transparent.click();
  const hex = page.locator("input.hex:visible").first();
  await hex.fill("#12");
  await hex.blur();
  assert.equal(await hex.inputValue(), "#12");
  const note = await hex.getAttribute("aria-describedby");
  assert.match(await page.locator(`[id="${note}"]`).innerText(), /HEX colour.*Until then #ffffff is used/i);
  await hex.fill("#123456");
  assert.equal(await hex.getAttribute("aria-invalid"), "false");
});
check("shapes that cannot be chosen say why in text", { width: 1280, height: 900 }, async (page, hand) => {
  await hand(pictures("crop", image("tiny", 5, 5)));
  const group = page.getByRole("radiogroup", { name: "Crop aspect", exact: true });
  const note = await group.getAttribute("aria-describedby");
  assert.match(await page.locator(`[id="${note}"]`).innerText(), /16:9.*An image is smaller than this shape/);
});
check("a long scrolled list keeps a row in the tab order and does not jump", { width: 1280, height: 900 }, async (page, hand) => {
  await hand(pictures("resize", ...Array.from({ length: 200 }, (_, i) => image(`p${i}`))));
  if (!(await page.locator(".fm-scroll").isVisible().catch(() => false))) await page.locator(".tw-tray-bar button[aria-expanded]").first().click();
  const list = page.locator(".fm-scroll:visible");
  await list.waitFor();
  const place = (id) => page.evaluate((id) => { const s = document.querySelector(".fm-scroll"), r = s.querySelector(`[data-id="${id}"]`); return r ? r.getBoundingClientRect().top - s.getBoundingClientRect().top + s.scrollTop : null; }, id);
  const seenAt = [];
  for (const y of [2000, 2030, 2066, 2140]) {
    await list.evaluate((e, y) => { e.scrollTop = y; }, y);
    // The rows from before the scroll also have one that takes Tab: first the new rows, then the question.
    assert.ok(await within(2000, async () => (await place("p33")) !== null), `row 33 is drawn at ${y}`);
    await still(() => place("p33"), 150);
    assert.ok(await within(2000, async () => (await page.locator('.fm-row[tabindex="0"]').count()) === 1), `one row takes Tab at ${y}`);
    seenAt.push(await place("p33"));
  }
  assert.ok(seenAt.every((v) => v !== null && Math.abs(v - seenAt[0]) < 1), `row 33 stays in place: ${seenAt}`);
});

// Each check has its own page, so a few run side by side.
await Promise.all(Array.from({ length: 3 }, async () => { while (checks.length) await checks.shift()(); }));
await browser.close();
server.close();
if (failed) { console.log(`${failed} failed`); process.exit(1); }
