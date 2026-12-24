// Utility and data tools driven like a person would: what changed between two
// files, groups of duplicates, new names, split parts, and where a data file
// stops being valid. Also checks the colouring never alters a line.
//   FILEWIRL_SHOTS=/tmp/utility node scripts/check-utility-tools.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import { extname, join, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { readChanges, sideBySide, within } from "../apps/studio/src/diff.ts";
import { languageOf, pieces } from "../apps/studio/src/syntax.ts";
import { toolDoubles } from "./tool-doubles.mjs";

// What the engine writes for two versions of a price list.
const report = `prices.txt: 120 bytes
prices-new.txt: 131 bytes

The files differ, first at byte 31.
2 lines added and 1 removed.

--- prices.txt
+++ prices-new.txt
@@ -8,4 +8,5 @@
 # Fees
-delivery = 4.50
+delivery = 5.25
+packing = 1.00
 returns = 0
 @@ not a heading
@@ -40,0 +42,1 @@
+last = yes
`;
const rows = readChanges(report);
assert.deepEqual(rows.map((r) => (r.kind === "gap" ? `gap ${r.lines}` : `${r.kind} ${r.old} ${r.new}`)), ["gap 7", "same 8 8", "del 9 9", "add 10 9", "add 10 10", "same 10 11", "same 11 12", "gap 29", "add 41 42"]);
assert.deepEqual(sideBySide(rows).map((p) => ("gap" in p ? p.gap : [p.left?.old, p.right?.new])), [7, [8, 8], [9, 9], [undefined, 10], [10, 11], [11, 12], 29, [undefined, 42]]);
assert.deepEqual(within("delivery = 4.50", "delivery = 5.25")[1].filter((p) => p.changed).map((p) => p.t), ["5.25"]);
const samples = {
  json: ['{"a\\"b": [1.5e3, true, null, "x: y"]}', '"unfinished'], yaml: ["name: Ada # note", "- &id001 'it''s'", "url: http://x.org/a#b", "---"], toml: ["[server.http]", 'day = 2026-05-02T10:00:00Z', "on = true # yes"],
  xml: ['<a:b x="1" y=\'2\'>t &amp; u</a:b>', "<!-- open"], md: ["## Title", "- **bold** `code` [link](x)"], csv: ['a,"b ""c"", d",12'], srt: ["00:00:01,000 --> 00:00:02,000"], log: ["plain <text>"],
};
for (const [extension, lines] of Object.entries(samples)) for (const line of lines) {
  const cut = pieces(line, languageOf(extension));
  assert.equal(cut.map((p) => p.t).join(""), line);
  if (extension !== "log") assert(cut.some((p) => p.c), `${extension}: ${line} has no colour`);
}
assert.deepEqual(pieces("url: http://x.org/a#b", "yaml").filter((p) => p.c === "com"), []);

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
    await page.addInitScript((report) => {
      const real = window.__TAURI_INTERNALS__.invoke;
      window.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === "reveal_chosen") { window.__shown = args.id; return null; }
        if (command === "run_file_tool" && !args.options.preview) {
          window.__native.ran = JSON.parse(JSON.stringify(args));
          const done = (name, notices, more = {}) => ({ outputs: [{ id: `r-${args.tool}`, name, bytes: 900, directory: false }], source_bytes: 1000, notices, ...more });
          if (args.tool === "file-compare") return done("prices compared.txt", window.__same ? ["The two files are identical, byte for byte."] : ["The files differ, first at byte 31.", "2 lines added and 1 removed."]);
          if (args.tool === "duplicates") return done("Duplicate files.csv", ["1 group of identical files"], { groups: window.__same ? [] : [{ identical: true, files: [0, 2], folders: ["Reports", "Old reports"] }, { identical: false, files: [1, 2], folders: ["Notes", "Old reports"] }] });
          if (args.tool === "barcode-read") return done("codes.txt", []);
          if (args.tool === "file-report") return done("File information.csv", []);
        }
        if (command === "run_file_tool") window.__plan = args.options;
        if (command === "preview_text" && args.id === "r-file-compare") return { text: window.__same ? "The two files are identical, byte for byte.\n" : report, truncated: false };
        if (command === "preview_text" && args.id === "r-barcode-read") return { text: "EAN-13: 4006381333931\n", truncated: false };
        if (command === "preview_text") return { text: '{\n  "region": "North",\n  "revenue": 48210,\n}\n', truncated: false, check: { valid: false, problem: { message: "trailing comma", line: 4, column: 1 } } };
        return real(command, args);
      };
    }, report);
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
    const run = (name) => page.getByRole("button", { name, exact: true }).last().click();
    const ran = () => page.evaluate(() => window.__native.ran.options);
    const flip = (name) => page.getByRole("switch", { name, exact: true }).or(page.getByRole("checkbox", { name, exact: true })).first().click();

    await open("file-compare", "Compare files");
    await flip("Ignore spacing");
    await run("Compare");
    const changes = page.getByRole("region", { name: "Changed lines" });
    await changes.getByText("7 unchanged lines").waitFor();
    assert.equal((await ran()).ignore_space, true);
    assert.equal((await ran()).ignore_case, undefined);
    assert.deepEqual(await changes.locator("mark").allTextContents(), ["4.50", "5.25"]);
    await page.getByText("2 changes", { exact: true }).waitFor();
    await page.getByRole("button", { name: "Next change" }).click();
    await page.getByRole("button", { name: "Next change" }).click();
    await page.getByText("Change 2 of 2").waitFor();
    assert(await page.getByRole("button", { name: "Next change" }).isDisabled());
    await shot("compare");
    await page.getByRole("radio", { name: "One column" }).or(page.getByRole("button", { name: "One column" })).first().click();
    await changes.getByText("packing = 1.00").waitFor();
    assert.equal(await changes.locator("tbody tr:not(.skip)").count(), 7);
    await shot("compare-one");
    // The files themselves are one click away.
    const show = page.getByRole("group", { name: "Show", exact: true }).or(page.getByRole("radiogroup", { name: "Show", exact: true })).first();
    await show.getByText("Files", { exact: true }).click();
    await page.locator("[data-page]").first().waitFor();
    await show.getByText("Result", { exact: true }).click();
    await changes.waitFor();

    await open("duplicates", "Find duplicates");
    await run("Find duplicates");
    await page.getByText(/^1 group of identical files\. The extra copies take up/).waitFor();
    await page.getByText("in Old reports").first().waitFor();
    await shot("duplicates");
    await page.getByRole("radio", { name: "Look alike" }).or(page.getByRole("button", { name: "Look alike", exact: true })).first().click();
    assert.equal(await page.locator(".groups > li").count(), 1);
    await page.getByRole("button", { name: /^Show .* in its folder/ }).first().click();
    assert(await page.evaluate(() => window.__shown));

    await open("file-report", "File information");
    await page.getByRole("group", { name: "Tool actions" }).getByRole("button").last().click();
    await page.locator(".answer table.grid").getByText("48210").waitFor();
    await shot("report");

    await open("file-split", "Split a file");
    // It starts with a size that splits this file; sizes that can't are off and say why.
    const tooBig = page.getByRole("radio", { name: "650 MB" });
    assert(await tooBig.isDisabled());
    assert.equal(await tooBig.locator("xpath=..").getAttribute("title"), "Larger than this file");
    await page.getByRole("radio", { name: "10 MB" }).check();
    await page.getByText(/^5 parts: 4 of 10/).waitFor();
    await shot("split");

    await open("batch-rename", "Rename files");
    const pattern = page.getByRole("textbox", { name: "Pattern" });
    await page.getByRole("button", { name: "Number", exact: true }).click();
    assert.equal(await pattern.inputValue(), "{name}-{n}");
    assert(await page.getByRole("button", { name: "Number", exact: true }).isDisabled());
    await page.getByRole("textbox", { name: "Find", exact: true }).fill("Report");
    await flip("Any letter case");
    await page.getByRole("button", { name: "Advanced" }).or(page.locator("summary", { hasText: "Advanced" })).first().click();
    const pick = (name) => page.getByRole("radio", { name, exact: true }).or(page.getByRole("button", { name, exact: true })).first().click();
    await page.getByRole("group", { name: "Number files by" }).or(page.getByRole("radiogroup", { name: "Number files by" })).first().getByText("Name", { exact: true }).click();
    await pick("Underscore");
    await page.waitForFunction(() => window.__plan?.spaces === "underscore");
    const plan = await page.evaluate(() => window.__plan);
    assert.equal(plan.ignore_case, true);
    assert.equal(plan.order, "name");
    await shot("rename");

    // A text result starts right under its Result/Original switch and fills the rest.
    await open("barcode-read", "Read barcodes");
    await run("Read barcodes");
    await page.locator(".table-preview.answer .editor").waitFor();
    const under = await page.evaluate(() => document.querySelector(".table-preview.answer .editor").getBoundingClientRect().top - document.querySelector(".stage-switch").getBoundingClientRect().bottom);
    assert(under >= 0 && under < 30, `the text result starts ${under} px under its switch`);
    await shot("text-result");

    await open("data-format", "Format or minify data", ".editor");
    await page.getByRole("alert").getByText("Line 4, column 1: trailing comma").waitFor();
    await page.getByText("Not valid JSON").waitFor();
    await page.getByRole("button", { name: "Go to line 4" }).click();
    assert.equal(await page.locator("li.fault").textContent(), "}");
    await shot("data");

    assert.deepEqual(errors, []);
    await page.context().close();
  }));
  console.log("✓ Utilities: comparisons, duplicates, reports, split parts, names and data errors; both themes, axe clean");
} finally {
  await browser.close();
  server.close();
}
