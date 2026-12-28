// The PDF page editor driven like a person would: marks that follow text, pen,
// lines, handles, turning, undo, zoom, the page rail, search to redact and
// filling fields on the page. Checks what would be sent to the engine.
//   FILEWIRL_SHOTS=/tmp/editor node scripts/check-pdf-editor.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import { extname, join, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";

const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(import.meta.dirname, "../apps/studio/dist"));
const shots = process.env.FILEWIRL_SHOTS;
if (shots) await mkdir(shots, { recursive: true });
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  const body = path.startsWith(web + sep) && types[extname(path)] ? await readFile(path).catch(() => null) : null;
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ ignoreDefaultArgs: ["--hide-scrollbars"] });
const near = (a, b, by = 0.01) => assert.ok(Math.abs(a - b) <= by, `${a} is not near ${b}`);

/** Windows draws scrollbars that take up space. The page must settle without the
 *  browser reporting that a view kept resizing itself. */
async function withWideScrollbars([width, height]) {
  const page = await (await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" })).newPage();
  await page.addInitScript(() => {
    window.__errors = [];
    addEventListener("error", (e) => window.__errors.push(e.message));
    addEventListener("DOMContentLoaded", () => {
      const style = document.createElement("style");
      style.textContent = "* { scrollbar-width: auto !important; scrollbar-color: auto !important } ::-webkit-scrollbar { width: 15px !important; height: 15px !important }";
      document.head.append(style);
    });
  });
  await page.addInitScript(toolDoubles);
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  await page.evaluate(() => (window.__tool = "pdf-sign"));
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Sign and add to PDF");
  await page.keyboard.press("Enter");
  await page.locator("main button.choose:visible").filter({ hasText: /^Choose/ }).first().click();
  await page.locator(".stage-paper > img").waitFor();
  const settings = page.locator(".pdf-settings");
  const tool = (name) => settings.getByRole("button", { name, exact: true }).click();
  await tool("Signature");
  await settings.getByText("Type", { exact: true }).click();
  await settings.getByLabel("Your name").fill("Ada Lovelace");
  await tool("Add to page");
  await tool("Text");
  await settings.getByLabel("Text", { exact: true }).last().fill("Signed by CI");
  await page.waitForTimeout(300);
  assert.deepEqual(await page.evaluate(() => window.__errors), [], `${width} x ${height}`);
  await page.context().close();
}

try {
  if (process.env.FILEWIRL_TEST_BROWSER !== "webkit") await Promise.all([[1012, 701], [1028, 740]].map(withWideScrollbars));
  await Promise.all(["light", "dark"].map(async (theme) => {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 860 }, colorScheme: theme, reducedMotion: "reduce" })).newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(toolDoubles);
    const open = async (id, title) => {
      await page.goto(`http://127.0.0.1:${server.address().port}`);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate((t) => (window.__tool = t), id);
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(title);
      await page.keyboard.press("Enter");
      await page.locator("main button.choose:visible").filter({ hasText: /^Choose/ }).first().click();
      await page.locator(".stage-paper > img").waitFor();
    };
    const shot = async (name) => {
      if (shots) await page.screenshot({ path: join(shots, `${name}-${theme}.png`) });
      const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
      assert.deepEqual(found.map((v) => `${name} ${v.id} ${v.nodes.map((n) => n.target).join(" ")}`), []);
    };
    const settings = page.locator(".pdf-settings");
    const tool = (name) => settings.getByRole("button", { name, exact: true }).click();
    const paper = page.locator(".stage-paper");
    const drag = async (points, { shift } = {}) => {
      const b = await paper.boundingBox();
      const at = ([x, y]) => [b.x + x * b.width, b.y + y * b.height];
      await page.mouse.move(...at(points[0]));
      await page.mouse.down();
      if (shift) await page.keyboard.down("Shift");
      for (const p of points.slice(1)) await page.mouse.move(...at(p), { steps: 6 });
      await page.mouse.up();
      if (shift) await page.keyboard.up("Shift");
    };
    const sent = async (confirm) => {
      await page.evaluate(() => (window.__native.last = null));
      await page.locator(".tool-action-bar button.primary:visible").click();
      if (confirm) await page.getByRole("button", { name: confirm, exact: true }).click();
      await page.waitForFunction(() => window.__native.last);
      return page.evaluate(() => window.__native.last.request);
    };

    // Sign and add ---------------------------------------------------------------
    await open("pdf-sign", "Sign and add to PDF");
    await tool("Highlight");
    await page.waitForFunction(() => window.__native.calls.includes("pdf_edit_text")); // the words to follow
    await page.waitForTimeout(100);
    // From "for" on the first line to "or" on the second: two lines of words.
    await drag([[0.21, 0.157], [0.6, 0.184]]);
    assert.equal(await page.locator('.mark-annotation[data-kind="highlight"]').count(), 2);
    await tool("Arrow");
    await drag([[0.3, 0.6], [0.6, 0.62]], { shift: true });
    await tool("Pen");
    await drag([[0.15, 0.5], [0.2, 0.46], [0.25, 0.5], [0.3, 0.46]]);
    await drag([[0.33, 0.48], [0.4, 0.48]]);
    assert.equal(await page.locator(".mark-shape polyline").count(), 2, "strokes join into one drawing");
    await tool("Ellipse");
    await drag([[0.55, 0.42], [0.85, 0.55]]);
    await tool("Signature");
    await settings.getByText("Type", { exact: true }).click();
    await settings.getByLabel("Your name").fill("Alex Morgan");
    await shot("signature");
    await settings.getByRole("switch", { name: /Keep it on this computer/ }).check();
    await tool("Add to page");
    const signature = page.getByRole("button", { name: /^Signature on page 1/ });
    await signature.waitFor();
    await page.waitForFunction(() => window.__native.calls.includes("signature_save"));
    // Corner handles keep a picture's shape; the opposite corner stays put.
    const rect = () => page.locator('.stage-box[data-tone="signature"]').evaluate((e) => { const s = e.style, p = e.parentElement; return { x: parseFloat(s.left), y: parseFloat(s.top), w: (parseFloat(s.width) * p.clientWidth) / 100, h: (parseFloat(s.height) * p.clientHeight) / 100, right: parseFloat(s.left) + parseFloat(s.width) }; });
    const before = await rect();
    const grip = async (edge, dx, dy) => {
      const b = await page.locator(`.stage-handle[data-edge="${edge}"]`).boundingBox();
      await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
      await page.mouse.down();
      await page.mouse.move(b.x + dx, b.y + dy, { steps: 5 });
      await page.mouse.up();
    };
    await grip("nw", 30, 10);
    const after = await rect();
    assert.ok(after.w < before.w);
    near(after.w / after.h, before.w / before.h, 0.05);
    near(after.right, before.right, 0.2);
    await grip("turn", 60, 20);
    const angle = Number(await settings.getByRole("spinbutton", { name: "Turn" }).inputValue());
    assert.ok(angle > 10 && angle < 170, `turned ${angle}`);
    await shot("marks");
    // Undo reaches back one step at a time and redo returns.
    const total = await page.locator(".stage-box").count();
    await page.waitForTimeout(450);
    await page.locator(".stage-canvas").focus();
    await page.keyboard.press("ControlOrMeta+z");
    assert.equal(await signature.count(), 1);
    for (let i = 0; i < 4 && (await signature.count()); i++) await page.keyboard.press("ControlOrMeta+z");
    assert.equal(await page.locator(".stage-box").count(), total - 1);
    for (let i = 0; i < 6; i++) await page.keyboard.press("ControlOrMeta+Shift+z");
    assert.equal(await page.locator(".stage-box").count(), total);
    await tool("Text");
    await settings.getByLabel("Text", { exact: true }).fill("Approved by\nAlex Morgan");
    await settings.getByText("Centre", { exact: true }).click();
    await shot("text");
    const { action } = await sent();
    assert.deepEqual(action.items.map((i) => i.kind), ["highlight", "line", "ink", "ellipse", "image", "text"]);
    const [highlight, arrow, ink, , image, text] = action.items;
    assert.equal(highlight.rects.length, 2);
    assert.equal(arrow.arrow, true);
    near(arrow.from[1], arrow.to[1], 0.002);
    near(arrow.from[0], 0.3);
    assert.equal(ink.strokes.length, 2);
    near(ink.strokes[1][0][0], 0.33);
    near(ink.strokes[0][0][1], 0.5);
    assert.equal(image.angle, angle);
    assert.equal(text.text, "Approved by\nAlex Morgan");
    assert.equal(text.align, "center");

    // The result takes the settings' place; nothing behind it has moved.
    await settings.getByRole("button", { name: "Open PDF" }).waitFor();
    assert.deepEqual(await page.evaluate(() => [...document.querySelectorAll("main, main *")].filter((e) => getComputedStyle(e).overflowY === "hidden" && e.scrollTop > 0).map((e) => e.className)), []);
    await shot("saved");

    // Zoom and the rail ------------------------------------------------------------
    // Where scrollbars take up space, leaving a zoomed page gives that space back
    // a frame or two later, so read the width once it has stopped changing.
    const wide = () => paper.evaluate((e) => new Promise((done) => {
      let last = -1, same = 0;
      const look = () => {
        const { width } = e.getBoundingClientRect();
        same = width === last ? same + 1 : 0;
        last = width;
        if (same === 5) done(width);
        else requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    }));
    const fitted = await wide();
    await page.getByRole("button", { name: "Fit width" }).click();
    assert.ok((await wide()) > fitted);
    await page.getByRole("button", { name: /^Zoom \d+%/ }).click();
    near(await wide(), (595 * 96) / 72, 1);
    await page.getByRole("button", { name: "Fit page" }).click();
    near(await wide(), fitted, 1);
    assert.deepEqual(await page.locator(".page-rail").evaluate((el) => { el.scrollLeft = 50; return [el.scrollLeft, el.scrollWidth - el.clientWidth]; }), [0, 0], "the page strip does not scroll sideways");
    await page.locator('.page-rail [data-page="3"]').click();
    assert.equal(await page.locator('.page-rail [aria-current="page"]').getAttribute("data-page"), "3");
    // The page list shows small sheets that fit it, whatever size they were drawn at.
    const sheets = await page.evaluate(() => {
      const rail = document.querySelector(".page-rail").getBoundingClientRect();
      return [...document.querySelectorAll(".rail-paper")].map((p) => { const b = p.getBoundingClientRect(); return b.width > 40 && b.left >= rail.left && b.right <= rail.right && getComputedStyle(p).boxShadow !== "none"; });
    });
    assert(sheets.length > 1 && sheets.every(Boolean), "a page in the list has no sheet or runs outside the list");
    assert.equal(await page.locator(".stage-box").count(), 0);

    // Redact -----------------------------------------------------------------------
    await open("pdf-redact", "Redact PDF");
    await settings.getByLabel("Words to find").fill("alex morgan");
    await settings.getByLabel("Words to find").press("Enter");
    await settings.getByText("6 matches").waitFor();
    await settings.getByText("1 page has no text to search").waitFor();
    await tool("Mark match 1");
    assert.equal(await page.locator('.stage-box[data-tone="redact"]').count(), 1);
    await tool("Mark all");
    await shot("redact");
    const redaction = await sent("Redact and save");
    assert.deepEqual(redaction.action.areas.map((a) => a.page), [1, 1, 2, 2, 3, 3]);
    // A second area goes beside the first, not on top of it.
    await page.getByRole("button", { name: "Change settings and run again" }).click();
    const boxes = page.locator('.stage-box[data-tone="redact"]'), had = await boxes.count();
    for (let n = 1; n <= 3; n++) { await tool("Add an area to this page"); await boxes.nth(had + n - 1).waitFor(); }
    const corners = await boxes.evaluateAll((all) => all.map((b) => { const r = b.getBoundingClientRect(); return `${Math.round(r.x)},${Math.round(r.y)}`; }));
    assert.equal(new Set(corners).size, corners.length, `areas lie on top of each other: ${corners.join(" ")}`);

    // Fill -------------------------------------------------------------------------
    await open("pdf-fill", "Fill PDF form");
    await paper.getByLabel("Country, on the page").selectOption("Kenya");
    await paper.getByRole("checkbox", { name: "I agree to the terms, on the page" }).click();
    await paper.getByRole("button", { name: "Plan: basic, on the page" }).click();
    await shot("fill");
    const filled = await sent();
    assert.equal(filled.action.values.Country, "Kenya");
    assert.equal(filled.action.values["I agree to the terms"], true);
    assert.equal(filled.action.values.Plan, "basic");

    assert.deepEqual(errors, []);
    await page.context().close();
  }));
} finally {
  await browser.close();
  server.close();
}
console.log("The PDF editor marks, turns, undoes, zooms, finds and fills correctly.");
