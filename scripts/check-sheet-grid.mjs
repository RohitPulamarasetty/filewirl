// The table view driven like a person would: scrolling through a long sheet,
// searching it, selecting and adding up, and changing cells. Checks what the
// engine would be asked for.
//   FILEWIRL_SHOTS=/tmp/sheets node scripts/check-sheet-grid.mjs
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
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch();

try {
  await Promise.all(["light", "dark"].map(async (theme) => {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 860 }, colorScheme: theme, reducedMotion: "reduce" })).newPage();
    page.setDefaultTimeout(8000);
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(toolDoubles);
    const open = async (id, title, ready = ".tw-settings:visible") => {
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
    const cell = (r, c) => page.locator(`[data-cell="${r}:${c}"]`);
    const foot = page.locator(".sheet .foot");
    const count = () => page.evaluate(() => window.__native.views.length);

    await open("sheet-edit", "Edit a table", ".sheet .table-scroll");
    await cell(1, 2).getByText("48210").waitFor();
    // Reset leaves the sheet on screen ready to save, though nothing has to be read again.
    const first = page.locator(".tool-action-bar button.primary:visible"), reset = page.locator("main").getByRole("button", { name: "Reset", exact: true }).first();
    const savedSheet = async () => {
      await page.evaluate(() => (window.__native.ran = null));
      await first.click();
      await page.waitForFunction(() => window.__native.ran);
      return page.evaluate(() => window.__native.ran.options.sheet);
    };
    await page.waitForTimeout(600); // past the pause before the table is read
    await reset.click();
    assert.equal(await savedSheet(), "Sales", "Reset, then save");
    // From another sheet it goes back to the first one, and that is the one saved.
    await page.locator(".sheet-tabs").getByRole("button", { name: "Targets", exact: true }).click();
    await page.locator('.sheet-tabs [aria-pressed="true"], .sheet-tabs [aria-current="true"]').filter({ hasText: "Targets" }).waitFor();
    await reset.click();
    await page.locator('.sheet-tabs [aria-pressed="true"], .sheet-tabs [aria-current="true"]').filter({ hasText: "Sales" }).waitFor();
    assert.equal(await savedSheet(), "Sales", "Reset on another sheet, then save");
    await open("sheet-edit", "Edit a table", ".sheet .table-scroll");
    await cell(1, 2).getByText("48210").waitFor();
    // While another sheet is being read, the columns of the one before can't be changed or saved under its name.
    const save = page.locator(".tool-action-bar button.primary:visible"), rename = page.getByLabel("New name for Region");
    await rename.fill("Area");
    await page.evaluate(() => {
      const native = window.__TAURI_INTERNALS__, answer = native.invoke;
      native.invoke = async (command, args, options) => {
        if (command === "preview_table" && args.options?.sheet === "Targets") await new Promise((go) => (window.__read = go));
        return answer(command, args, options);
      };
    });
    const sheet = (name) => page.locator(".sheet-tabs").getByRole("button", { name, exact: true });
    assert.equal(await page.getByRole("combobox", { name: "Sheets", exact: true }).count(), 0, "one place chooses the sheet");
    // Leaving a sheet with unsaved changes asks first, and Cancel keeps them.
    await sheet("Targets").click();
    const question = page.getByRole("dialog", { name: "Leave “Sales” without saving?" });
    await question.getByText("1 renamed column", { exact: false }).waitFor();
    await question.getByRole("button", { name: "Cancel" }).click();
    assert.equal(await rename.inputValue(), "Area");
    assert.equal(await page.evaluate(() => !!window.__read), false, "nothing was read");
    await sheet("Targets").click();
    await question.getByRole("button", { name: "Undo and switch" }).click();
    await page.waitForFunction(() => window.__read);
    assert.equal(await rename.count(), 0, "the last sheet's columns are still offered");
    assert(await save.isDisabled(), "the new sheet could be saved with the last one's columns");
    await page.evaluate(() => window.__read());
    await rename.waitFor();
    assert.equal(await rename.inputValue(), "", "a new sheet starts with its own names");
    assert(await save.isEnabled());
    await sheet("Sales").click();
    await page.waitForFunction(() => document.querySelector(".sheet-tabs .on")?.textContent === "Sales");
    await cell(1, 2).getByText("48210").waitFor();
    assert(await page.locator("table.grid tbody tr").count() < 60, "only rows on screen exist");
    // Scrolling is worked out from the row height, so a stylesheet must not change it.
    assert.deepEqual(await page.locator("table.grid tbody tr:not(.gap)").evaluateAll((rows) => [...new Set(rows.map((r) => r.getBoundingClientRect().height))]), [32]);
    // Selecting and adding up.
    await cell(1, 2).click();
    await cell(4, 2).click({ modifiers: ["Shift"] });
    await foot.getByText("4 cells · 4 filled · Sum 192,846 · Average 48,211.5").waitFor();
    await shot("selection");
    await page.getByRole("button", { name: "Add up column C" }).click();
    await foot.getByText(/1,203 filled · 1,203 different · Sum 58,719,633/).waitFor();
    // Keys move, and the far end is read when it is reached.
    await cell(3, 0).click();
    await page.keyboard.press("ArrowRight");
    assert.equal(await page.evaluate(() => document.activeElement.dataset.cell), "3:1");
    const before = await count();
    await page.keyboard.press("Control+ArrowDown");
    await cell(1203, 1).getByText("Retail").waitFor();
    assert(await count() > before);
    assert.equal(await page.evaluate(() => document.activeElement.dataset.cell), "1203:1");
    // The heading row stays in view.
    const heading = await cell(0, 2).boundingBox(), area = await page.locator(".sheet .table-scroll").boundingBox();
    assert(heading.y >= area.y - 1 && heading.y < area.y + 40, `${heading.y} ${area.y}`);
    // Searching the whole sheet jumps to rows that were never loaded.
    await page.getByRole("searchbox", { name: "Search the sheet" }).fill("overdue");
    await page.getByText("1 of 1", { exact: true }).waitFor();
    await cell(901, 7).getByText("Overdue").waitFor();
    assert(await cell(901, 7).evaluate((e) => e.classList.contains("hit") && e.classList.contains("on")));
    await shot("search");
    await page.getByRole("searchbox", { name: "Search the sheet" }).fill("nowhere");
    await page.getByText("No matches").waitFor();
    // Changing a cell far down, and one by typing over it; Escape leaves it.
    await cell(901, 7).dblclick();
    await page.keyboard.press("ControlOrMeta+a");
    await page.keyboard.type("Paid");
    await page.keyboard.press("Enter");
    await cell(901, 7).getByText("Paid").waitFor();
    await page.keyboard.type("Late");
    await page.keyboard.press("Escape");
    assert.equal((await cell(902, 7).textContent()).trim(), "Open");
    await page.getByText("1 cell changed").waitFor();
    await shot("edited");
    await page.evaluate(() => (window.__native.ran = null));
    await page.locator(".tool-action-bar button.primary:visible").click();
    await page.waitForFunction(() => window.__native.ran);
    assert.deepEqual(await page.evaluate(() => window.__native.ran.options.edit.cells), [{ row: 902, column: 8, value: "Paid" }]);

    // Where nothing can be changed, typing does nothing.
    await open("sheet-convert", "Convert spreadsheets", ".sheet .table-scroll");
    await cell(2, 0).dblclick();
    await page.keyboard.type("x");
    assert.equal(await page.locator(".cell-input").count(), 0);

    assert.deepEqual(errors, []);
    await page.context().close();
  }));
  console.log("✓ Table view: long sheets, search, selection totals and cell changes; both themes, axe clean");
} finally {
  await browser.close();
  server.close();
}
