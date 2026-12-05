// Responsiveness audit: screenshots every Studio page and workspace at several
// window sizes, both themes and interface scales, and reports measurable
// layout problems (page overflow, clipped labels, controls smaller than 24 px,
// controls outside the window). IPC doubles stand in for the native side, so
// this audits layout only; native behaviour is verified in the installed app.
//
//   node scripts/capture-ui-audit.mjs OUTPUT_DIR [--quick]
//
// OUTPUT_DIR must be outside the repository: screenshots are review material,
// not source.
import { createServer } from "node:http";
import { readFile, stat, mkdir, writeFile } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium } from "../website/node_modules/playwright/index.mjs";
const root = resolve(import.meta.dirname, "..");
const out = process.argv[2] && resolve(process.argv[2]);
if (!out || out.startsWith(root + sep)) throw Error("Give an output folder outside the repository.");
const quick = process.argv.includes("--quick");
const only = process.argv.find((a) => a.startsWith("--only="))?.slice(7).split(",");
const web = resolve(root, "apps/studio/dist");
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
const preview = "data:image/png;base64," + (await readFile(resolve(root, "website/samples/thumbnail.png"))).toString("base64");

const sizes = quick
  ? [["small", 360, 640], ["standard", 1280, 800]]
  : [["small", 360, 640], ["narrow", 640, 720], ["standard", 1280, 800], ["wide", 1680, 1000], ["maximised", 1920, 1080]];
const scales = quick ? [1] : [1, 1.4];
const pages = [
  ["home", null],
  ["all-tools", "all tools"],
  ["images", "images"],
  ["selection", "images"],
  ["pdf", "pdf"],
  ["utilities", "file utilities"],
  ["history", "history"],
  ["settings", "settings"],
  ["convert", "convert images"],
  ["compress", "compress images"],
  ["resize", "resize images"],
  ["crop", "crop images"],
  ["watermark", "watermark images"],
  ["combine", "combine images"],
  ["split", "split image"],
  ["animation", "extract gif frames"],
  ["metadata", "image metadata"],
  ["colour", "adjust colours"],
  ["images-pdf", "images to pdf"],
  ["pdf-organise", "organise pdf pages"],
  ["editor", "images"],
  ["documents", "convert documents"],
  ["csv", "clean csv"],
  ["archive", "create an archive"],
  ["audio", "convert audio"],
  ["rename", "rename files"],
];

await mkdir(out, { recursive: true });
const problems = [];
const browser = await chromium.launch({ headless: true });
try {
  for (const [sizeName, width, height] of sizes)
    for (const theme of ["light", "dark"])
      for (const scale of scales) {
        if (scale !== 1 && theme === "dark") continue;
        // Native interface scale zooms the webview like page zoom: the layout sees a
        // smaller CSS viewport at a higher pixel ratio, and media queries respond.
        const context = await browser.newContext({ viewport: { width: Math.round(width / scale), height: Math.round(height / scale) }, deviceScaleFactor: scale, colorScheme: theme, reducedMotion: "reduce" });
        await context.addInitScript(({ preview, scale }) => {
          localStorage.setItem("filewirl-interface-scale", "1");
          const file = (id, name, w, h) => ({ id, name, info: { format: "png", width: w, height: h, bytes: 453240, alpha: true, icc: false, editable: true } });
          const files = [file("a", "harbour-at-dawn.png", 1600, 1067), file("b", "portrait-of-a-lighthouse-keeper.png", 900, 1200)];
          const doc = (id, name, pages) => ({ id, name, info: { pages, version: "1.7", bytes: 120000 * pages, title: null, author: null, subject: null, keywords: null, creator: null, producer: null, xmp: false, outlines: false, forms: false, tagged: false, protected: false, links: false, sizes: Array.from({ length: pages }, () => [595, 842, 0]) } });
          const docs = [doc("p1", "annual-report-2026.pdf", 6), doc("p2", "appendix.pdf", 2)];
          window.__TAURI_INTERNALS__ = {
            metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
            transformCallback: () => 1,
            unregisterCallback: () => {},
            invoke: async (command, args) => {
              // No native zoom here: the preview falls back to CSS zoom.
              if (command.startsWith("plugin:webview")) throw Error("no native zoom in the audit");
              if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
              if (command === "choose_any_files") return { kind: "chosen", files, pdfs: 0, skipped: [] };
              if (command === "choose_images") return files;
              if (command === "compatible_image_tools") return ["convert", "compress", "resize", "crop", "rotate", "adjust", "watermark", "canvas", "metadata", "redact", "palette", "icons", "combine", "split", "images-pdf"];
              if (command === "preview_image" || command === "preview_edits") return preview;
              if (command === "image_pdf_layout") return args.items.map((_, i) => ({ width: 595.28, height: 841.89, placements: [{ input_index: i, x: 28, y: 300, width: 539, height: 300, clip: [28, 28, 539, 786] }] }));
              if (command === "pdf_selection") return docs;
              if (command === "choose_documents" || command === "choose_document_folder") {
                const ext = (args?.extensions ?? ["csv"])[0];
                const report = (b) => ({ family: "data", format: ext, bytes: b, details: [["Rows", "1,204"]], items: [] });
                return { files: [{ id: "d1", name: `quarterly-sales.${ext}`, report: report(48210) }, { id: "d2", name: `regional-targets.${ext}`, report: report(9120) }], rejected: [] };
              }
              if (command === "pdf_pages") return [];
              if (command === "utility_selection" || command === "file_selection") return [];
              if (command === "animation_selection") return null;
              if (command === "inspect_image_metadata") return { fields: [], location: false, camera: false, dates: false, software: false, comments: false };
              if (command === "plugin:window|is_focused") return true;
              if (command === "history_list")
                return { enabled: true, retention_days: 30, available: true, entries: [
                  { id: "h1", at_ms: Date.now() - 120000, operation: "compress", title: "Compress images", files: 4, failed: 0, cancelled: false, input_formats: ["jpeg"], output_formats: ["jpeg"], input_bytes: 4_000_000, output_bytes: 1_200_000, folder: null, outputs: [], settings: null },
                  { id: "h2", at_ms: Date.now() - 86_400_000, operation: "pdf-merge", title: "Merge PDFs", files: 3, failed: 0, cancelled: false, input_formats: ["pdf"], output_formats: ["pdf"], input_bytes: 900_000, output_bytes: 880_000, folder: null, outputs: [], settings: null },
                ] };
              return null;
            },
          };
        }, { preview, scale });
        const page = await context.newPage();
        const errors = [];
        let current = "start";
        page.on("pageerror", (e) => errors.push(`${current}: ${e.message} ${e.stack?.split("\n")[1]?.trim() ?? ""}`));
        await page.goto(base);
        await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
        // Two images selected, as after Choose files.
        await page.getByRole("button", { name: "Choose files", exact: true }).click();
        await page.waitForTimeout(150);
        for (const [name, query] of pages.filter(([n]) => !only || n === "home" || only.includes(n))) {
          current = name;
          if (query) {
            // On Home, ⌘K focuses Home's own search; elsewhere it opens the palette.
            await page.keyboard.press("Control+k");
            const palette = page.getByRole("dialog", { name: "Search Filewirl" });
            const onHome = !(await palette.isVisible());
            const box = onHome ? page.getByRole("combobox", { name: "Find the right tool" }) : palette.getByRole("combobox");
            await box.waitFor();
            await box.fill(query);
            await page.keyboard.press("Enter");
            if (!onHome) await palette.waitFor({ state: "hidden" });
          } else {
            await page.keyboard.press("Control+1");
          }
          // The selection summary expanded, as after clicking "2 images selected".
          if (name === "selection") await page.getByRole("button", { name: /images? selected/ }).click();
          // Every edit at once, with the ICO options that add the most settings.
          // Files chosen, so the tool's settings show.
          if (["documents", "csv", "archive", "audio", "rename"].includes(name)) {
            await page.getByRole("button", { name: "Choose files", exact: true }).first().click({ timeout: 1500 }).catch(() => {});
            await page.waitForTimeout(200);
          }
          if (name === "editor") {
            await page.getByRole("button", { name: "Full image editor" }).click();
            await page.getByRole("button", { name: "ICO", exact: true }).click().catch(() => {});
          }
          await page.waitForTimeout(250);
          const label = `${name}-${sizeName}-${theme}-${scale}x`;
          await page.screenshot({ path: resolve(out, `${label}.png`), fullPage: false });
          const found = await page.evaluate(() => {
            const issues = [];
            const doc = document.documentElement;
            if (doc.scrollWidth > innerWidth + 1) issues.push(`page scrolls sideways by ${doc.scrollWidth - innerWidth}px`);
            const visible = (el) => {
              const r = el.getBoundingClientRect();
              const s = getComputedStyle(el);
              // Visually hidden labels (1 × 1 px) are for screen readers, not layout.
              return r.width > 1 && r.height > 1 && !el.closest(".sr-only") && s.visibility !== "hidden" && !el.closest("[hidden], [inert], dialog:not([open])");
            };
            const name = (el) => (el.getAttribute("aria-label") || el.textContent || "").trim().replace(/\s+/g, " ").slice(0, 40);
            // Chromium reports rectangles already scaled by CSS zoom.
            const zoom = 1;
            for (const el of document.querySelectorAll("button, a[href], input, select, [role=option], [role=tab], [role=switch], summary")) {
              if (!visible(el)) continue;
              const r = el.getBoundingClientRect();
              // Pointer targets: WCAG 2.2 minimum is 24 × 24 CSS px (inline text links are exempt).
              if ((r.width * zoom < 23.5 || r.height * zoom < 23.5) && !(el.tagName === "A" && getComputedStyle(el).display === "inline") && el.type !== "range" && el.type !== "checkbox" && el.type !== "radio")
                issues.push(`small target ${Math.round(r.width * zoom)}×${Math.round(r.height * zoom)} “${name(el)}”`);
              // Controls in a sideways-scrolling strip are reachable by scrolling.
              const scroller = (() => { for (let p = el.parentElement; p; p = p.parentElement) { const o = getComputedStyle(p).overflowX; if ((o === "auto" || o === "scroll") && p.scrollWidth > p.clientWidth) return true; } return false; })();
              if (!scroller && (r.right * zoom > innerWidth + 1 || r.left < -1)) issues.push(`control outside the window “${name(el)}”`);
            }
            for (const el of document.querySelectorAll("button, label, h1, h2, h3, strong, .option-text, .chip, small, p")) {
              if (!visible(el)) continue;
              const s = getComputedStyle(el);
              const clips = s.overflow !== "visible" || s.textOverflow === "ellipsis";
              if (clips && el.scrollWidth > el.clientWidth + 2 && s.textOverflow !== "ellipsis") issues.push(`clipped text “${name(el)}”`);
            }
            return [...new Set(issues)];
          });
          for (const issue of found) problems.push(`${label}: ${issue}`);
        }
        for (const e of errors) problems.push(`${sizeName}-${theme}-${scale}x: page error on ${e}`);
        await context.close();
      }
} finally {
  await browser.close();
  server.close();
}
await writeFile(resolve(out, "problems.txt"), problems.join("\n") + "\n");
console.log(`${problems.length} layout findings; screenshots and problems.txt in the output folder.`);
