// The PDF page tools driven like a person would: blank pages while organising,
// splitting by bookmark and by size, turned and repeated watermarks, Bates
// numbers and the result view. Checks what would be sent to the engine.
//   FILEWIRL_SHOTS=/tmp/pdf-tools node scripts/check-pdf-tools.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import { extname, join, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { chooseOption } from "./choose-option.mjs";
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
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch();

try {
  await Promise.all(["light", "dark"].map(async (theme) => {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 860 }, colorScheme: theme, reducedMotion: "reduce" })).newPage();
    page.setDefaultTimeout(8000);
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(toolDoubles);
    const open = async (id, title, ready = ".pdf-settings:visible") => {
      await page.goto(`http://127.0.0.1:${server.address().port}`);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate((t) => (window.__tool = t), id);
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(title);
      await page.keyboard.press("Enter");
      await page.locator("main button.choose:visible").filter({ hasText: /^Choose/ }).first().click();
      await page.locator(ready).first().waitFor();
    };
    const shot = async (name) => {
      if (shots) await page.screenshot({ path: join(shots, `${name}-${theme}.png`) });
      const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
      assert.deepEqual(found.map((v) => `${name} ${v.id} ${v.nodes.map((n) => n.target).join(" ")}`), []);
    };
    const openAdvanced = async () => {
      const details = page.locator(".tw-settings:visible details.edit-disclosure").first();
      if (!(await details.evaluate((d) => d.open))) await details.locator("summary").click();
    };
    const settings = page.locator(".pdf-settings");
    const save = async () => {
      await page.evaluate(() => (window.__native.last = null));
      await page.locator(".tool-action-bar button.primary:visible").click();
      await page.waitForFunction(() => window.__native.last);
      const { request } = await page.evaluate(() => window.__native.last);
      // The result takes the settings' place until the person goes back to them.
      await page.getByRole("heading", { name: /saved$/i }).waitFor();
      return request;
    };
    const again = () => page.getByRole("button", { name: "Change settings and run again" }).click();

    await open("pdf-organize", "Organise PDF pages");
    const pages = page.getByRole("list", { name: "Pages in output order" });
    const count = await pages.getByRole("listitem").count();
    await pages.getByRole("button", { name: /^Page 2:/ }).click();
    await page.getByRole("button", { name: "Insert blank page" }).click();
    await pages.getByRole("button", { name: "Page 3: blank page, A4" }).waitFor();
    assert.equal(await pages.getByRole("listitem").count(), count + 1);
    await shot("organise-blank");
    await pages.getByRole("button", { name: "Page 3: blank page, A4" }).dblclick();
    await page.getByRole("dialog", { name: "Page 3 preview" }).getByText("Blank page").first().waitFor();
    await page.keyboard.press("Escape");
    let sent = await save();
    assert.deepEqual(sent.blanks, [{ at: 2, width: 595, height: 842 }]);
    assert.equal(sent.pages.reduce((n, r) => n + r.last - r.first + 1, 0), count);
    await shot("organise-saved");
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    assert.equal(await pages.getByRole("listitem").count(), count);

    // A long document: few cards exist, and a page dragged to the edge scrolls on.
    await page.addInitScript(() => {
      const real = window.__TAURI_INTERNALS__.invoke;
      window.__TAURI_INTERNALS__.invoke = async (command, args) => {
        const reply = await real(command, args);
        if (command === "choose_pdfs" && localStorage.getItem("long")) {
          const [doc] = reply.documents;
          doc.info.pages = 2000;
          doc.info.sizes = Array.from({ length: 2000 }, () => [595, 842, 0]);
          reply.documents = [doc];
        }
        return reply;
      };
    });
    await page.evaluate(() => localStorage.setItem("long", "1"));
    await open("pdf-organize", "Organise PDF pages");
    await page.waitForFunction(() => document.querySelectorAll(".pdf-page-card").length < 100);
    const board = page.locator(".pdf-board");
    const grab = await pages.getByRole("button", { name: /^Page 1:/ }).boundingBox(), around = await board.boundingBox();
    await page.mouse.move(grab.x + 30, grab.y + 40);
    await page.mouse.down();
    await page.mouse.move(grab.x + 60, around.y + around.height - 6, { steps: 6 });
    await page.waitForFunction(() => document.querySelector(".pdf-board").scrollTop > 1500);
    await page.mouse.move(grab.x + 60, around.y + around.height / 2, { steps: 3 });
    await page.mouse.up();
    await page.getByText(/^1 page moved to position \d+\./).first().waitFor();
    const [run] = (await save()).pages;
    assert(run.first === 2 && run.last > 15, "page 1 went past the pages first on screen");
    await page.getByRole("textbox", { name: "Select pages by number" }).fill("1990");
    await page.getByRole("textbox", { name: "Select pages by number" }).press("Enter");
    await page.getByRole("button", { name: "Preview page" }).click();
    await page.getByRole("dialog", { name: "Page 1990 preview" }).waitFor();
    await page.keyboard.press("Escape");
    await pages.getByRole("button", { name: /^Page 1990:/ }).waitFor();
    await page.evaluate(() => localStorage.removeItem("long"));

    await open("pdf-split", "Split PDF");
    await settings.getByRole("radio", { name: "Bookmarks" }).check();
    const files = page.getByRole("list", { name: "Files that will be created" }).getByRole("listitem");
    assert.deepEqual(await files.evaluateAll((l) => l.map((e) => e.querySelector(":scope > button > span:last-of-type").innerText.replace(/\s+/g, " "))), ["File 1 Page 1", "Overview Pages 2–5", "Accounts Pages 6–12"]);
    await shot("split-bookmarks");
    assert.deepEqual((await save()).split, { kind: "bookmarks" });
    await again();
    await settings.getByRole("radio", { name: "File size" }).check();
    await settings.getByRole("spinbutton", { name: "Largest file" }).fill("2.5");
    await shot("split-size");
    assert.deepEqual((await save()).split, { kind: "max_size", bytes: 2_500_000 });

    await open("pdf-watermark", "Watermark PDF");
    const marks = page.locator('[data-page="1"] .pdf-marks text');
    await marks.first().waitFor();
    assert.equal(await marks.count(), 1);
    await settings.getByRole("switch", { name: "Repeat over the page" }).check();
    const many = await marks.count();
    assert(many > 5, `${many} repeats`);
    await settings.getByRole("radio", { name: "Angle", exact: true }).check();
    await settings.getByRole("slider", { name: "Angle" }).fill("30");
    await settings.getByRole("slider", { name: "Spacing" }).fill("200");
    assert((await marks.count()) < many);
    await settings.getByRole("radio", { name: "Under the page" }).check();
    await page.waitForTimeout(250);
    await shot("watermark-repeat");
    const { watermark } = (await save()).options.stamp;
    assert.deepEqual([watermark.angle, watermark.tile, watermark.gap, watermark.behind, watermark.diagonal], [30, true, 200, true, false]);

    await open("pdf-number", "Add page numbers");
    await chooseOption(page.getByRole("combobox", { name: "Style", exact: true }), "bates");
    await settings.getByRole("textbox", { name: "Before the number" }).fill("ACME-");
    await settings.getByRole("spinbutton", { name: "Start at" }).fill("120");
    assert.equal(await marks.first().textContent(), "ACME-000120");
    await shot("number-bates");
    const { page_numbers } = (await save()).options.stamp;
    assert.deepEqual([page_numbers.format, page_numbers.digits, page_numbers.start], ["ACME-{n}", 6, 120]);

    await open("pdf-crop", "Crop PDF", ".tw-settings:visible");
    const panel = page.locator(".tw-settings:visible");
    const margin = (name) => panel.getByRole("spinbutton", { name, exact: true });
    const frame = page.getByRole("group", { name: /^Crop frame/ }).first();
    await frame.waitFor();
    // The left edge follows the pointer: a tenth of A4's 210 mm.
    const paper = await frame.boundingBox();
    await page.mouse.move(paper.x + 4, paper.y + paper.height / 2);
    await page.mouse.down();
    await page.mouse.move(paper.x + 4 + paper.width / 10, paper.y + paper.height / 2, { steps: 5 });
    await page.mouse.up();
    assert.equal(await margin("Left").inputValue(), "21");
    // Arrow keys move an edge a millimetre at a time, Shift ten.
    await frame.getByRole("slider", { name: /^Crop from the bottom( of page 1)?$/ }).focus();
    await page.keyboard.press("Shift+ArrowUp");
    await page.keyboard.press("ArrowUp");
    assert.equal(await margin("Bottom").inputValue(), "11");
    await shot("crop-frame");
    await panel.getByRole("button", { name: "Trim white edges" }).click();
    await page.getByText("White edges measured on all 3 pages.").first().waitFor();
    assert(Number(await margin("Left").inputValue()) > 5);
    await shot("crop-white");

    await open("video-convert", "Convert video", ".tw-settings:visible");
    await chooseOption(panel.getByRole("combobox", { name: "Save as", exact: true }), "webm");
    await openAdvanced();
    await panel.getByRole("switch", { name: "Crop the picture" }).check();
    const scene = await page.getByRole("group", { name: /^Crop frame/ }).boundingBox();
    assert(Math.abs(scene.width / scene.height - 16 / 9) < 0.01, "the frame covers the letterboxed picture");
    await page.mouse.move(scene.x + scene.width - 4, scene.y + scene.height - 4);
    await page.mouse.down();
    await page.mouse.move(scene.x + scene.width * 0.75 - 4, scene.y + scene.height * 0.5 - 4, { steps: 5 });
    await page.mouse.up();
    assert(Math.abs(Number(await margin("Right").inputValue()) - 480) <= 2);
    assert(Math.abs(Number(await margin("Bottom").inputValue()) - 540) <= 2);
    // Dragging inside moves the whole frame and keeps its size.
    // Whole pixels, as a pointer moves: one of them is several of the video's.
    const inside = [Math.round(scene.x + scene.width * 0.3), Math.round(scene.y + scene.height * 0.2)], by = Math.round(scene.width * 0.1);
    await page.mouse.move(...inside);
    await page.mouse.down();
    await page.mouse.move(inside[0] + by, inside[1], { steps: 5 });
    await page.mouse.up();
    const [l, r] = [Number(await margin("Left").inputValue()), Number(await margin("Right").inputValue())];
    assert(Math.abs(l - (by / scene.width) * 1920) <= 2 && Math.abs(l + r - 480) <= 3, `${l} ${r} after ${by}px of ${scene.width}`);
    await shot("crop-video");

    await open("pdf-compress", "Compress PDF");
    const compressed = await save();
    assert.deepEqual([compressed.options.repack, compressed.options.smaller_only], [true, true]);
    await page.getByLabel("Size before and after").waitFor();
    await shot("compress-saved");
    assert.deepEqual(errors, []);
    await page.context().close();
  }));
  console.log("✓ PDF page tools: blank pages, bookmark and size splits, repeated and turned watermarks, Bates numbers, results; both themes, axe clean");
} finally {
  await browser.close();
  server.close();
}
