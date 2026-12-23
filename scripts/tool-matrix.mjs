// Measures, for every tool in the registry, which parts of the shared workspace it really renders
// once files are loaded (IPC doubles): header, file tray and manager, preview surface, settings head,
// output footer. Writes docs/upgrade/product-tool-matrix.md. Observations only: nothing is assumed.
import { createServer } from "node:http";
import { readFile, stat, writeFile } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(root, "apps/studio/dist");
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf", ".webm": "video/webm" };
const server = createServer(async (req, res) => {
  try {
    const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
    if (!path.startsWith(web + sep) || !types[extname(path)] || !(await stat(path)).isFile()) throw Error();
    res.writeHead(200, { "content-type": types[extname(path)] });
    res.end(await readFile(path));
  } catch { res.writeHead(404); res.end(); }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();
const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, reducedMotion: "reduce" });
await context.addInitScript(toolDoubles);
const page = await context.newPage();

const survey = () => {
  const q = (s) => document.querySelector(s);
  const visible = (el) => !!el && el.getBoundingClientRect().width > 1 && getComputedStyle(el).visibility !== "hidden";
  const surface = q(".workbench") ? "image workspace"
    : q(".files-tools") ? "file workspace"
    : q(".pdf-tools") ? "PDF workspace"
    : q(".combine-workspace, .split-workspace, .animation-workspace, .checksum-workspace, .pdf-workspace") ? "specialist workspace"
    : "tool page";
  const preview =
    q(".media-preview") ? "player + waveform"
    : q(".files-preview .editor") ? "text / data editor view"
    : q("table.grid") ? "spreadsheet grid"
    : q(".archive-tree") ? "archive table"
    : q(".merge-groups") ? "merged pages by file"
    : q(".pdf-board .pdf-sheet, .pdf-board canvas, .pdf-board img, .pdf-board svg") ? "PDF page board"
    : q(".preview-area canvas, .preview-area img, .stage canvas, .stage img") ? "image canvas"
    : q(".files-preview .document-preview") ? "document pages / slides"
    : q(".files-preview") ? "preview panel"
    : "none";
  return {
    surface,
    header: visible(q("main h1")),
    settingsHead: !!q(".panel-head, .settings-head, .inspector-title"),
    footer: !!q(".tool-action-bar"),
    tray: !!q(".files-list, .file-panel-head, .pdf-documents, .files-dock-head"),
    preview,
  };
};

const rows = [];
for (const tool of registry) {
  const row = { id: tool.id, title: tool.title, category: tool.category };
  try {
    await page.goto(base);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await page.evaluate((id) => (window.__tool = id), tool.id);
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
    await page.keyboard.press("Enter");
    await page.getByRole("heading", { level: 1, name: tool.title }).waitFor({ timeout: 5000 });
    if (tool.id === "qr-create") await page.getByLabel("Text or link").fill("https://example.com");
    if (tool.id === "barcode-create") await page.getByLabel("Text or number").fill("4006381333931");
    await page.locator("main button.choose:visible").filter({ hasText: /^(Choose (files|images|image|PDFs|PDF|GIF)|Use a list of lines)$/ }).first().click({ timeout: 4000 }).catch(() => {});
    await page.waitForTimeout(500);
    Object.assign(row, await page.evaluate(survey));
    const toggle = page.locator("button.tw-tray-toggle, button.image-file-context-toggle, button.pdf-files-toggle").first();
    row.manager = "none";
    if (await toggle.count()) {
      await toggle.click().catch(() => {});
      await page.waitForTimeout(200);
      row.manager = (await page.locator(".fm").count()) ? "shared file manager" : (await page.locator(".file-rows").count()) ? "image panel (select, remove, drag/button reorder, thumbnails)" : "tray";
    } else if (await page.locator(".file-rows").count()) row.manager = "image panel (select, remove, drag/button reorder, thumbnails)";
  } catch (e) {
    row.error = String(e.message).split("\n")[0];
  }
  rows.push(row);
  process.stdout.write(".");
}
await browser.close();
server.close();

const yes = (b) => (b ? "yes" : "NO");
const lines = [
  "# Tool migration matrix",
  "",
  `Generated by \`node scripts/tool-matrix.mjs\` on ${new Date().toISOString().slice(0, 10)}. Each row is observed in a real browser (1280x800, IPC doubles, files loaded). \"NO\" means the surface was not found, not that it is planned.`,
  "",
  "| Tool | Category | Workspace | Header | Tray | File manager | Preview surface | Settings head | Output footer |",
  "|---|---|---|---|---|---|---|---|---|",
  ...rows.map((r) => r.error
    ? `| ${r.title} | ${r.category} | error: ${r.error} | | | | | | |`
    : `| ${r.title} | ${r.category} | ${r.surface} | ${yes(r.header)} | ${yes(r.tray)} | ${r.manager} | ${r.preview} | ${yes(r.settingsHead)} | ${yes(r.footer)} |`),
  "",
  `Tools measured: ${rows.length}. Errors: ${rows.filter((r) => r.error).length}.`,
];
await writeFile(resolve(root, "docs/upgrade/product-tool-matrix.md"), lines.join("\n") + "\n");
console.log(`\nwrote docs/upgrade/product-tool-matrix.md (${rows.length} tools)`);
