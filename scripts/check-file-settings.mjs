// File tool settings contract with IPC doubles: what a visible setting sends to
// the engine, reset to defaults, and an action that stays in view. The engine
// itself is covered by its own tests.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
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

let browser;
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, reducedMotion: "reduce" });
  await context.addInitScript(() => {
    localStorage.setItem("filewirl-welcomed-v1", "yes");
    window.__format = "csv";
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
      transformCallback: () => 1,
      unregisterCallback: () => {},
      invoke: async (command, args) => {
        if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
        if (command === "choose_documents") {
          const format = window.__format;
          const file = (id, name) => ({ id, name: `${name}.${format}`, report: { family: "data", format, bytes: 100, details: [], items: [] } });
          return { files: [file("a", "one"), file("b", "two")], rejected: [] };
        }
        if (command === "file_selection" || command === "pdf_selection" || command === "utility_selection") return [];
        if (command === "preview_table") return { sheets: ["one"], sheet: "one", rows: [["a"]], total_rows: 1, total_columns: 1, delimiter: ",", notices: [] };
        if (command === "history_list") return { enabled: false, retention_days: 30, available: true, entries: [] };
        if (command === "run_file_tool") {
          window.__run = { tool: args.tool, options: args.options };
          return { outputs: [{ id: "o", name: "out", bytes: 1, directory: false }], source_bytes: 1, notices: [] };
        }
        return null;
      },
    };
  });
  const page = await context.newPage(), errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  const settings = page.getByRole("region", { name: "Settings", exact: true });
  const saveAs = settings.getByLabel("Save as");
  const open = async (title, format) => {
    await page.keyboard.press("Control+k");
    const palette = page.getByRole("dialog", { name: "Search Filewirl" });
    const box = (await palette.isVisible()) ? palette.getByRole("combobox") : page.getByRole("combobox", { name: "Find the right tool" });
    await box.fill(title);
    await page.keyboard.press("Enter");
    await page.getByRole("heading", { name: title, exact: true, level: 1 }).waitFor();
    await page.evaluate((f) => (window.__format = f), format);
    const choose = page.getByRole("button", { name: /^(Choose files|\+ Add files)$/ }).first();
    await choose.click();
    await settings.waitFor();
  };
  const run = async () => {
    await page.evaluate(() => (window.__run = null));
    await settings.locator("button.run").click();
    await page.waitForFunction(() => window.__run);
    return page.evaluate(() => window.__run.options);
  };

  // Merge and clean choose their output by delimiter, which the engine reads.
  await open("Clean CSV", "csv");
  assert.equal("delimiter" in (await run()), false, "CSV keeps its own delimiter");
  await saveAs.selectOption("tsv");
  assert.deepEqual(await run(), { delimiter: "tab", trim: true, dedupe: true, drop_empty: true });
  await open("Merge CSV files", "tsv");
  assert.equal(await saveAs.inputValue(), "tsv", "TSV input stays TSV");
  await saveAs.selectOption("csv");
  assert.equal((await run()).delimiter, ",");
  await open("Split CSV", "csv");
  assert.equal(await saveAs.count(), 0, "parts keep their format");

  // Text output from a spreadsheet carries the chosen line endings.
  await open("Convert spreadsheets", "xlsx");
  await saveAs.selectOption("txt");
  await settings.getByLabel("Line endings").selectOption("crlf");
  assert.equal((await run()).line_endings, "crlf");

  // Layout controls appear only for formats that use them.
  await open("Convert data files", "json");
  await saveAs.selectOption("yaml");
  assert.equal(await settings.getByRole("radiogroup", { name: "Layout" }).count(), 0);
  assert.equal("pretty" in (await run()), false);
  await saveAs.selectOption("xml");
  await settings.getByRole("radiogroup", { name: "Layout" }).waitFor();
  assert.equal(await settings.getByLabel("Indent").count(), 0);

  // TAR compresses nothing; Reset restores the opening settings.
  await open("Create an archive", "csv");
  await saveAs.selectOption("tar");
  assert.equal(await settings.getByLabel("Compression").count(), 0);
  await settings.getByRole("button", { name: "Reset", exact: true }).click();
  assert.equal(await saveAs.inputValue(), "zip");
  assert.equal(await settings.getByLabel("Compression").inputValue(), "6");

  // A long settings panel keeps its action on screen.
  await open("Edit a table", "csv");
  await page.evaluate(() => scrollTo(0, 0));
  const action = await settings.locator("button.run").boundingBox();
  assert.ok(action.y + action.height <= 720, `action below the window at ${action.y}`);

  assert.deepEqual(errors, []);
  console.log("File tool settings contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
