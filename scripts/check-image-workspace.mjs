// UI contracts use IPC doubles. check-studio.py verifies the real native worker path.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat, mkdir } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
// Output formats are one-click chips when suggested, otherwise in the searchable list.
/** Opens every Advanced section, as clicking its summary would. */
const openAdvanced = (page) =>
  page.locator("details.edit-disclosure > summary", { hasText: /^Advanced$/ }).evaluateAll((all) =>
    all.forEach((summary) => summary.parentElement.open || summary.click()),
  );

async function chooseFormat(page, name) {
  const chip = page.locator(".format-quick").getByRole("button", { name, exact: true });
  if (await chip.count()) return chip.click();
  await page.getByRole("combobox", { name: "Output format", exact: true }).click();
  // Match the option's label exactly, so "JPEG" does not also match "JPEG XL".
  await page
    .locator(".choice-popup")
    .getByRole("option")
    .filter({ has: page.locator(".choice-text > span", { hasText: new RegExp(`^${name}$`) }) })
    .click();
}
import { misnamed } from "./ui-names.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { chooseOption, chosenOption, offeredOptions } from "./choose-option.mjs";
import { soon, still } from "./ui-wait.mjs";
const root = resolve(import.meta.dirname, "..");
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const web = resolve(
  process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"),
);
const types = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".png": "image/png",
  ".woff2": "font/woff2",
};
const server = createServer(async (req, res) => {
  try {
    const path = resolve(
      web,
      "." +
        new URL(req.url, "http://localhost").pathname.replace(
          /^\/$/,
          "/index.html",
        ),
    );
    if (
      !path.startsWith(web + sep) ||
      !types[extname(path)] ||
      !(await stat(path)).isFile()
    )
      throw Error();
    res.writeHead(200, {
      "content-type": types[extname(path)],
      "cache-control": "no-store",
    });
    res.end(await readFile(path));
  } catch {
    res.writeHead(404);
    res.end();
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const preview =
  "data:image/png;base64," +
  (await readFile(resolve(root, "website/samples/thumbnail.png"))).toString(
    "base64",
  );
let browser;
try {
  const webkitRun=process.env.FILEWIRL_TEST_BROWSER==="webkit";
  browser = await (webkitRun ? webkit : chromium).launch({
    headless: true,
    ...(!webkitRun && process.env.FILEWIRL_CHROMIUM
      ? { executablePath: process.env.FILEWIRL_CHROMIUM }
      : {}),
  });
  for (const width of process.env.FILEWIRL_UI_WIDTHS?.split(",").map(
    Number,
  ) ?? [1160, 1050]) // 360-900 px use a settings drawer/sheet over the stage: see check-tablet.mjs
    for (const theme of process.env.FILEWIRL_UI_THEMES?.split(",") ?? ["light", "dark"]) {
      const context = await browser.newContext({
        viewport: { width, height: width <= 1050 ? 580 : 850 },
        colorScheme: theme,
        hasTouch: true,
        reducedMotion: "reduce",
      });
      // Event recorder for failure diagnosis: what reached the page, in order, with the values.
      await context.addInitScript(() => {
        const log = (window.__events = []);
        const label = (el) => (el && (el.getAttribute?.("aria-label") || el.textContent?.slice(0, 20) || el.tagName)) || "";
        for (const type of ["input", "change", "keydown", "click", "wheel", "focusin"]) {
          document.addEventListener(
            type,
            (e) => {
              log.push([Math.round(performance.now()), type, label(e.target), e.target?.value ?? "", e.key ?? "", e.ctrlKey ? "ctrl" : ""]);
              if (log.length > 60) log.shift();
            },
            true,
          );
        }
      });
      await context.addInitScript(
        ({ preview }) => {
          const file = {
            id: "first",
            name: "earth.png",
            info: {
              format: "png",
              width: 512,
              height: 512,
              bytes: 453240,
              alpha: true,
              icc: false,
              editable: true,
            },
          };
          window.__cropRequests = [];
          window.__previewRequests = [];
          window.__editRequests = [];
          window.__previewActive = 0;
          window.__previewMaximum = 0;
          try { localStorage.setItem("filewirl-welcomed-v1", "yes"); } catch {}
          window.__TAURI_INTERNALS__ = {
            metadata: {
              currentWindow: { label: "studio" },
              currentWebview: { label: "studio" },
            },
            transformCallback: () => 1,
            unregisterCallback: () => {},
            invoke: async (command, args) => {
              if (command === "subscribe_image_drop") {
                window.__dropUpdates = args.updates;
                return null;
              }
              if (command === "enable_image_drop") {
                window.__dropEnabled = args.enabled;
                return null;
              }
              if (command === "cancel_image_drop") {
                window.__dropCancels = (window.__dropCancels ?? 0) + 1;
                window.__dropUpdates.onmessage({ state: "cancelled" });
                return null;
              }
              if (command === "image_pdf_layout") {
                window.__pdfLayouts ??= [];window.__pdfLayouts.push(args);
                return args.items.map((_,i)=>({width:595.2756,height:841.8898,placements:[{input_index:i,x:28,y:300,width:539,height:300,clip:[28,28,539,786]}]}));
              }
              if (command === "create_image_pdf") {
                window.__pdfSaves ??= [];window.__pdfSaves.push(args);
                args.progress.onmessage({stage:"reading",completed:1,total:args.items.length});
                return {id:"pdf-token",name:"Images.pdf",pages:args.items.length,images:args.items.length,bytes:4500,files:1,directory:false};
              }
              if (command === "open_result") {window.__opened=args.id;return null;}
              if (command === "open_wirl_settings") {window.__wirlSettingsOpened=true;return null;}
              if (command === "compatible_image_tools") return ["convert","compress","resize","crop","rotate","adjust","watermark","canvas","metadata","redact","palette","icons","images-pdf"];
              if (command === "selection")
                return { files: [], smoke: false, checksum: false, host_settings: true };
              if (command === "choose_output_directory")
                return { id: "output-folder-token", name: "Exports" };
              if (command === "choose_watermark")
                return { ...file, id: "watermark-token", name: "logo.png" };
              if (command === "utility_selection") return [];
              if (command === "animation_selection") return null;
              if (command === "choose_animation")
                return {
                  id: "animation-token",
                  name: "motion.gif",
                  bytes: 4096,
                  info: {
                    width: 200,
                    height: 100,
                    loop_count: 0,
                    duration_ms: 60,
                    frames: [0, 1, 2].map((index) => ({
                      index,
                      delay_ms: index * 20,
                      left: 0,
                      top: 0,
                      width: 200,
                      height: 100,
                      disposal: 1,
                      transparent: true,
                      interlaced: false,
                    })),
                  },
                };
              if (command === "preview_animation") {
                window.__animationPreviews ??= [];
                window.__animationPreviews.push(args);
                return preview;
              }
              if (command === "save_animation_frames") {
                window.__folderSaves ??= [];
                window.__folderSaves.push(args);
                args.progress.onmessage({
                  stage: "encoding",
                  completed_frames: 1,
                  total_frames: 3,
                });
                if (window.__holdFrames) {
                  await new Promise(
                    (resolve) => (window.__releaseFrames = resolve),
                  );
                  throw "Cancelled.";
                }
                return {
                  id: "frames-token",
                  name: "motion-frames",
                  frames: 3,
                  width: 200,
                  height: 100,
                  bytes: 4096,
                };
              }
              if (command === "save_animation_frame") {
                window.__animationSaves ??= [];
                window.__animationSaves.push(args);
                if (window.__holdAnimation) {
                  await new Promise(
                    (resolve) => (window.__releaseAnimation = resolve),
                  );
                  throw "Cancelled.";
                }
                return {
                  id: "frame-token",
                  name: `motion-frame-00${args.index + 1}.png`,
                  index: args.index,
                  width: 200,
                  height: 100,
                  bytes: 2048,
                  delay_ms: args.index * 20,
                };
              }
              if (command === "reveal_result") {
                window.__revealed = args.id;
                return null;
              }
              if (command === "choose_images")
                return { skipped: [], files: [
                  file,
                  {
                    ...file,
                    id: "second",
                    name: "smaller.png",
                    info: { ...file.info, width: 320, height: 240 },
                  },
                ] };
              if (command === "preview_image") {
                window.__previewRequests.push(args);
                window.__previewMaximum = Math.max(
                  window.__previewMaximum,
                  ++window.__previewActive,
                );
                await new Promise((resolve) => setTimeout(resolve, 15));
                window.__previewActive--;
                return preview;
              }
              if (command === "plugin:window|is_focused") {
                if (window.__focusError) throw Error("Focus unavailable");
                return !window.__inactive;
              }
              if (command === "plugin:window|set_theme") return null;
              if (command === "inspect_image_metadata") {
                window.__metadataRequests ??= [];
                window.__metadataRequests.push(args);
                return {
                  total_fields: 2,
                  has_gps: args.id !== "saved-token",
                  has_icc_profile: false,
                  truncated: false,
                  fields: [
                    {
                      id: "artist",
                      name: "Artist",
                      value: "Fixture Artist",
                      value_truncated: false,
                      group: "authorship",
                      ifd: 0,
                    },
                    {
                      id: "date",
                      name: "DateTimeOriginal",
                      value: "2020:01:02 03:04:05",
                      value_truncated: false,
                      group: "capture_time",
                      ifd: 0,
                    },
                  ],
                };
              }
              if (command === "extract_palette") {
                window.__paletteRequests ??= [];
                window.__paletteRequests.push(args);
                return {
                  colour_space: "srgb",
                  pixel_count: 100,
                  visible_pixels: 100,
                  colours: [
                    { rgb: [255, 0, 0], hex: "#FF0000", weight_percent: 75 },
                    { rgb: [0, 0, 255], hex: "#0000FF", weight_percent: 25 },
                  ],
                };
              }
              if (command === "cancel_job") {
                window.__editCancelled = true;
                window.__releaseEditPreview?.();
                window.__releaseAnimation?.();
                window.__releaseFrames?.();
                return null;
              }
              if (command === "preview_edits") {
                window.__editRequests.push(args);
                window.__editCancelled = false;
                window.__previewMaximum = Math.max(
                  window.__previewMaximum,
                  ++window.__previewActive,
                );
                try {
                  if (window.__holdEditPreview)
                    await new Promise((resolve) => {
                      window.__releaseEditPreview = resolve;
                    });
                  else await new Promise((resolve) => setTimeout(resolve, 15));
                  if (window.__editCancelled) throw "Cancelled.";
                  return {
                    input_id: args.id,
                    width: window.__sameSizePreview ? 512 : 256,
                    height: window.__sameSizePreview ? 512 : 256,
                    bytes: Math.min(12345, args.options.target_bytes ?? 12345),
                    webp_compression: args.options.webp_compression,
                    quality: args.options.quality,
                    image: preview,
                    metadata_retained: [],
                  };
                } finally {
                  window.__previewActive--;
                  window.__releaseEditPreview = null;
                }
              }
              if (command === "run_job") {
                window.__cropRequests.push(args);
                return {
                  results: window.__comparisonResult
                    ? [
                        {
                          id: "saved-token",
                          metadata_retained: args.options.metadata?.authorship
                            ? ["Artist"]
                            : [],
                          input_id: args.ids[0],
                          input_name: "dropped.png",
                          name: "saved.webp",
                          bytes: window.__comparisonBytes ?? 100000,
                          width: 320,
                          height: 200,
                        },
                      ]
                    : [],
                  failures: [],
                  cancelled: false,
                };
              }
              if (command.startsWith("history_")) {
                const view = (window.__historyView ??= { enabled: true, retention_days: 90, available: true, entries: [] });
                window.__historyCalls ??= [];
                window.__historyCalls.push([command, args]);
                if (command === "history_list") return structuredClone(view);
                if (command === "history_record") {
                  if (!view.enabled) return false;
                  const r = args.record;
                  view.entries.unshift({ id: `h${view.entries.length}`, at_ms: Date.now(), operation: r.operation, title: r.title, files: r.files, failed: r.failed, cancelled: r.cancelled, input_formats: r.input_formats, output_formats: ["webp"], input_bytes: r.input_bytes, output_bytes: r.outputs.reduce((n, o) => n + o.bytes, 0), folder: "Pictures", outputs: r.outputs.map((o) => ({ name: "saved.webp", bytes: o.bytes, width: o.width, height: o.height, available: true })), settings: r.settings });
                  return true;
                }
                if (command === "history_remove") view.entries = view.entries.filter((e) => e.id !== args.id);
                if (command === "history_clear") view.entries = [];
                if (command === "history_configure") Object.assign(view, { enabled: args.enabled, retention_days: args.retentionDays });
                return null;
              }
              if (command === "subscribe_pdf_drop" || command === "enable_pdf_drop" || command === "subscribe_interface_zoom") return null;
              if (command === "document_layout") return Array.from({ length: 4 }, (_, i) => (i === 1 ? [842, 595] : [595, 842]));
              if (command === "pdf_pages" || command === "document_pages") {
                window.__pdfDrawn ??= [];
                window.__pdfDrawn.push(structuredClone(args));
                const sheet = (n) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="60" height="85"><rect width="60" height="85" fill="#fff"/><text x="30" y="50" font-size="30" text-anchor="middle">${n}</text></svg>`)}`;
                return args.pages.map((n) => ({ page: n, width: 60, height: 85, picture: sheet(n) }));
              }
              if (["pdf_selection", "choose_pdfs", "remove_pdf", "clear_pdfs", "save_pdf", "unlock_pdf"].includes(command)) {
                const docs = (window.__pdfDocs ??= []);
                window.__pdfCalls ??= [];
                window.__pdfCalls.push([command, command === "save_pdf" ? structuredClone(args.request) : structuredClone(args ?? null)]);
                const make = (id, name, pages) => ({ id, name, info: { pages, version: "1.7", bytes: 120000 * pages, title: name === "report.pdf" ? "Quarterly report" : null, author: null, subject: null, keywords: null, creator: "Writer", producer: null, xmp: true, outlines: name === "report.pdf", forms: false, tagged: false, protected: name === "locked.pdf", links: false, labels: name === "report.pdf" ? ["i", "ii", "Intro", "1"] : undefined, sizes: Array.from({ length: pages }, (_, i) => (i === 1 ? [842, 595, 0] : [595, 842, 0])) } });
                if (command === "pdf_selection") return structuredClone(docs);
                if (command === "choose_pdfs") {
                  const next = args.append ? [...docs] : [];
                  for (const doc of [make("pdf-a", "report.pdf", 4), make("pdf-b", "appendix.pdf", 2)].slice(0, args.append ? 2 : window.__pdfFirstChoice ?? 2))
                    if (!next.some((d) => d.id === doc.id)) next.push(doc);
                  window.__pdfDocs = next;
                  return { documents: structuredClone(next), rejected: args.append ? [] : [{ name: "locked.pdf", message: "This PDF is protected. Enter its password to open it.", locked: "lock-1" }, { name: "notes.txt", message: "Only PDF files open here.", locked: null }] };
                }
                if (command === "unlock_pdf") {
                  if (args.id !== "lock-1" || args.password !== "secret") throw "That password doesn't open this PDF.";
                  return structuredClone((window.__pdfDocs = [...docs, make("pdf-c", "locked.pdf", 3)]));
                }
                if (command === "remove_pdf") return structuredClone((window.__pdfDocs = docs.filter((d) => d.id !== args.id)));
                if (command === "clear_pdfs") return (window.__pdfDocs = []), null;
                const r = args.request;
                args.progress.onmessage({ stage: "validating" });
                const split = r.mode === "split" || r.mode === "images";
                return { id: `pdf-out-${(window.__pdfSaves = (window.__pdfSaves ?? 0) + 1)}`, name: r.mode === "images" ? "report-images" : split ? "report-split" : `${r.options.name ?? "report-edited"}.pdf`, pages: split ? 4 : r.pages.reduce((n, p) => n + p.last - p.first + 1, 0), files: split ? 4 : 1, bytes: r.options.images ? 180000 : 90000, source_bytes: 480000, images: r.options.images ? 3 : 0, directory: split, protected: !!r.options.protect };
              }
              if (command === "clear_selection") return null;
              throw Error(`Unexpected IPC: ${command}`);
            },
          };
        },
        { preview },
      );
      const page = await context.newPage(),
        errors = [];
      page.on("pageerror", (error) => errors.push(error.message));
      const openNavigation = async () => {
        if (
          await page
            .getByRole("button", { name: "Expand sidebar", exact: true })
            .isVisible()
        )
          await page
            .getByRole("button", { name: "Expand sidebar", exact: true })
            .click();
      };
      const collection=async(name)=>{await page.getByRole('combobox',{name:'Tool collection',exact:true}).click();await page.getByRole('option',{name,exact:true}).click();};
      const selectWorkspace = async (name) => {
        if(name==='Animation frames'){await page.keyboard.press('Control+k');await page.getByRole('dialog',{name:'Search Filewirl'}).getByRole('combobox').fill('gif frames');await page.keyboard.press('Enter');return;}
        // Sidebar entries only; the breadcrumb also offers an "Images" link back.
        const control = page.getByRole("complementary", { name: "Studio navigation" }).getByRole("button", { name, exact: true });
        if (!(await control.isVisible())) await openNavigation();
        await control.click();
        if(name==='Images')await page.getByRole('button',{name:'Full image editor',exact:true}).click();
      };
      await page.goto(base);
      await page.waitForLoadState("networkidle");
      await selectWorkspace("Home");
      await page.getByRole("heading", { name: "Popular tools", exact: true }).waitFor();
      assert.ok((await page.locator(".hm-bento li").count()) >= 6);
      await selectWorkspace("All tools");
      await page.getByRole("heading", { name: "All tools", exact: true }).waitFor();
      assert.equal(await page.getByRole("region", { name: "Available tools" }).locator(".catalog-open").count(), registry.length);
      assert.equal(await page.locator(".theme-system").count(), 0);
      await selectWorkspace("Settings");
      await page.getByRole("heading", { name: "Settings", exact: true }).waitFor();
      await page.getByRole("button", { name: "Appearance", exact: true }).click();
      assert(await page.getByRole("radiogroup", { name: "Theme", exact: true }).getByRole("radio", { name: "System", exact: true }).isChecked());
      // Application interface scale: Cmd/Ctrl +, -, 0 and the Settings control.
      {
        const mod = await page.evaluate(() => /Mac/.test(navigator.platform)) ? "Meta" : "Control";
        const scale = () => page.evaluate(() => document.documentElement.dataset.interfaceScale);
        await page.keyboard.press(`${mod}+Equal`);
        await soon(scale, "1.1");
        await page.keyboard.press(`${mod}+Shift+Equal`);
        await soon(scale, "1.25");
        await page.keyboard.press(`${mod}+Minus`);
        await soon(scale, "1.1");
        await soon(() => page.evaluate(() => localStorage.getItem("filewirl-interface-scale")), "1.1");
        await soon(() => page.getByRole("group", { name: "Interface size" }).locator("output").textContent(), "110%");
        await page.keyboard.press(`${mod}+Digit0`);
        await soon(scale, "1");
        await page.getByRole("button", { name: "Larger interface", exact: true }).click();
        await soon(scale, "1.1");
        await page.getByRole("group", { name: "Interface size" }).getByRole("button", { name: "Reset", exact: true }).click();
        await soon(scale, "1");
        for (let i = 0; i < 12; i++) await page.keyboard.press(`${mod}+Minus`);
        await soon(scale, "0.75");
        await page.keyboard.press(`${mod}+Digit0`);
        await soon(scale, "1");
        // The page is laid out anew: what is pressed next must have stopped moving,
        // or it is let go beside the button it was pressed on.
        await still(() => page.getByRole("button", { name: /^Wirl/ }).first().boundingBox());
      }
      await page.getByRole("button", { name: /^Wirl/ }).first().click();
      await page.getByRole("button",{name:"Open Wirl settings",exact:true}).click();
      await soon(() => page.evaluate(()=>window.__wirlSettingsOpened),true);
      assert.deepEqual((await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations.map(v => v.id), []);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
      await selectWorkspace("Home");
      assert.deepEqual((await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations.map(v => v.id), []);
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({ path: resolve(process.env.FILEWIRL_CAPTURE_DIR, `home-${width}-${theme}.png`) });
      }
      // Sidebar search, keyboard navigation and persisted compact state use the real UI.
      if (
        await page
          .getByRole("button", { name: "Expand sidebar", exact: true })
          .isVisible()
      )
        await page
          .getByRole("button", { name: "Expand sidebar", exact: true })
          .click();
      if (
        await page
          .getByRole("button", { name: "Close navigation", exact: true })
          .isVisible()
      ) {
        await page
          .getByRole("button", { name: "Close navigation", exact: true })
          .click();
      } else {
        await page
          .getByRole("button", { name: "Collapse sidebar", exact: true })
          .click();
      }
      assert.equal(
        await page
          .locator(".studio")
          .evaluate((el) => el.classList.contains("sidebar-collapsed")),
        true,
      );
      await page.reload();
      await page
        .getByRole("button", { name: "Expand sidebar", exact: true })
        .waitFor();
      // Ctrl/Cmd K opens the palette from anywhere, even with compact navigation.
      await selectWorkspace("History");
      await page.keyboard.press("Control+k");
      const palette = page.getByRole("dialog", { name: "Search Filewirl" });
      const toolSearch = palette.getByRole("combobox", { name: "Find the right tool" });
      await toolSearch.waitFor();
      assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("role")), "combobox");
      await toolSearch.fill("zzqxv");
      await palette.getByText(/No tool matches/).waitFor();
      await toolSearch.fill("sha256");
      assert.match((await palette.getByRole("option").first().textContent()).trim(), /^Verify a file/);
      assert.deepEqual((await new AxeBuilder({ page }).include(".command-palette").withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations.map((v) => v.id), []);
      await page.keyboard.press("Escape");
      await palette.waitFor({ state: "hidden" });
      // A click beside it closes it too, and presses nothing underneath.
      await page.keyboard.press("Control+k");
      await toolSearch.waitFor();
      const beside = await palette.boundingBox();
      await page.mouse.click(beside.x / 2, beside.y + beside.height / 2);
      await palette.waitFor({ state: "hidden" });
      await page.getByRole("heading", { name: "History", exact: true, level: 1 }).waitFor();
      await page.keyboard.press("Control+3");
      await page
        .getByRole("heading", { name: "PDF tools", exact: true })
        .waitFor();
      await selectWorkspace("Animation frames");
      await page
        .getByRole("heading", { name: "Extract GIF frames", exact: true, level: 1 })
        .waitFor();
      await page.keyboard.press("Control+2");
      await page.getByRole('button',{name:'Full image editor',exact:true}).click();
      await page
        .getByRole("heading", { name: "Image tools", exact: true })
        .waitFor();

      await page
        .getByRole("button", { name: "Choose images", exact: true })
        .click();
      await page.locator(".image-stage img, .tw-stage img").first().waitFor();
      // Up to 980px the settings are a drawer over the preview: closed on arrival, opened here so the
      // settings checks run unchanged, and closed again while the pointer works on the stage.
      const isDrawer = width <= 980;
      globalThis.__drawer = !isDrawer ? { show: async () => {}, hide: async () => {} } : {
        show: async () => { const b = page.locator(".tw-settings-open"); if (await b.isVisible()) await b.click(); },
        hide: async () => { const d = page.locator(".tw-drawer-close"); if (await d.isVisible()) await d.click(); },
      };
      assert.equal(await page.locator(".tw-settings").isVisible(), !isDrawer, "the narrow drawer starts closed");
      await globalThis.__drawer.show();
      // A short batch starts as the compact strip; the full file manager opens on request.
      assert.equal(await page.locator(".fm-row").first().isVisible(), false, "a short batch starts compact");
      await globalThis.__drawer.hide();
      await page.locator(".tw-tray-toggle").click();
      await page.locator(".fm-row").first().waitFor();
      // Cards are the default view; the compact list keeps thumbnails small.
      await page.getByRole("button", { name: "List", exact: true }).click();
      await globalThis.__drawer.show();
      // Thumbnails deliberately load only when they enter the viewport.
      await page.locator(".fm-row").last().scrollIntoViewIfNeeded();
      await page.locator(".fm-row").first().scrollIntoViewIfNeeded();
      await page.waitForFunction(
        () => document.querySelectorAll(".fm-row .fm-tile img").length === 2,
      );
      assert.equal(
        await page.evaluate(() => window.__previewMaximum),
        1,
        "Foreground previews and thumbnails share admission",
      );
      assert.ok(
        await page.locator(".fm-row .fm-tile").evaluateAll((elements) =>
          elements.every((element) => {
            const bounds = element.getBoundingClientRect();
            return bounds.width <= 64 && bounds.height <= 64;
          }),
        ),
        "Thumbnails stay within the compact file list",
      );
      const requests = await page.evaluate(() => window.__previewRequests);
      assert.ok(requests.some((request) => request.maxEdge === 2048));
      assert.equal(
        requests.filter((request) => request.maxEdge === 96).length,
        2,
      );
      assert.ok(
        requests.every(
          (request) => Object.keys(request).sort().join() === "id,maxEdge",
        ),
      );
      const webpMode = page.getByRole("radiogroup", {
        name: "Compression",
        exact: true,
      });
      // The file strip was opened for the thumbnail checks; close it so the settings have the room.
      if (await page.locator(".fm-row:visible").first().isVisible()) await page.locator(".tw-tray-toggle:visible").first().click();
      await chooseOption(webpMode, "lossy");
      await page.getByRole("radiogroup", { name: "Quality" }).getByRole("radio", { name: "Custom" }).check();
      const webpQuality = page.getByRole("slider", { name: /^Quality/ });
      await webpQuality.evaluate((el) => {
        el.value = "35";
        el.dispatchEvent(new Event("input", { bubbles: true }));
      });
      await chooseOption(webpMode, "lossless");
      assert.equal(await webpQuality.count(), 0);
      const zoom = page.getByRole("spinbutton", { name: "Zoom percentage" });
      // The percentage counts the file's 512 pixels, whatever size its preview has.
      const panZoom = 8; // far enough that the image overflows even the widest preview
      await zoom.fill(String(panZoom * 100));await zoom.press("Tab");
      const panButton = page.getByRole("button", { name: /^Centre Original/ });
      await panButton.focus();
      await page.waitForFunction((factor) => {
        const image = document.querySelector(".zoom-image");
        return (
          Math.abs(
            image.getBoundingClientRect().width - 512 * factor,
          ) < 1
        );
      }, panZoom);
      const viewport = page.locator(".preview-viewport");
      const scrollBefore = await viewport.evaluate(
        (element) => element.scrollLeft,
      );
      await page.keyboard.press("ArrowRight");
      assert.ok(
        (await viewport.evaluate((element) => element.scrollLeft)) >
          scrollBefore,
        "Focused preview supports keyboard panning",
      );
      assert.equal(await panButton.isVisible(), true);
      await panButton.click();
      await page.waitForFunction(() => {
        const pane = document.querySelector(".preview-viewport");
        return (
          Math.abs(
            pane.scrollLeft - (pane.scrollWidth - pane.clientWidth) / 2,
          ) <= 1
        );
      });
      const zoomAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        zoomAudit.violations.map((violation) => violation.id),
        [],
      );
      if (process.env.FILEWIRL_CAPTURE_DIR)
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `zoom-${width}-${theme}.png`,
          ),
        });
      await page.getByRole("button",{name:"Fit",exact:true}).evaluate((el) => el.click()); // the tablet drawer may cover the zoom bar
      await page.waitForFunction(() => {
        const pane = document.querySelector(".preview-viewport"),
          image = pane.querySelector("img");
        return (
          image.getBoundingClientRect().width <= pane.clientWidth + 1 &&
          image.getBoundingClientRect().height <= pane.clientHeight + 1
        );
      });

      await page
        .getByRole("button", { name: "Preview selected image", exact: true })
        .click();
      await page.waitForFunction(() =>
        document
          .querySelector(".edit-preview-note")
          ?.textContent.includes("Preview only"),
      );
      assert.equal(
        await page.evaluate(() => window.__cropRequests.length),
        0,
        "Preview never calls Save",
      );
      assert.equal(await page.locator(".result-note").count(), 0);
      assert.equal(
        await page
          .getByRole("button", { name: "Edit preview", exact: true })
          .getAttribute("aria-pressed"),
        "true",
      );
      const trial = await page.evaluate(() => window.__editRequests[0]);
      assert.equal(trial.id, "first");
      assert.equal(trial.attachments.output_directory_id, undefined);
      assert.equal(trial.options.name_index, 1);
      await page.getByRole("button", { name: "Compare", exact: true }).click();
      assert.equal(await page.locator(".comparison figure").count(), 2);
      assert.match(
        await page.locator(".image-caption").innerText(),
        /Trial encode · nothing saved/,
      );
      const trialAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        trialAudit.violations.map((violation) => violation.id),
        [],
      );
      if (process.env.FILEWIRL_CAPTURE_DIR)
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `edit-preview-${width}-${theme}.png`,
          ),
        });
      await chooseOption(page
        .getByRole("radiogroup", { name: "Rotation", exact: true }), "90");
      assert.match(
        await page.locator(".edit-preview-note").innerText(),
        /Settings changed/,
      );
      await page
        .getByRole("button", { name: "Update edit preview", exact: true })
        .click();
      await page.waitForFunction(
        () =>
          window.__editRequests.length === 2 &&
          document
            .querySelector(".edit-preview-note")
            ?.textContent.includes("Preview only"),
      );
      assert.equal(
        await page.evaluate(() => window.__editRequests[1].options.rotate),
        90,
      );
      // A pending/active trial can stop without losing the previous valid preview.
      await page.evaluate(() => {
        window.__holdEditPreview = true;
      });
      await page
        .getByRole("button", { name: "Preview selected image", exact: true })
        .click();
      await page.waitForFunction(() => !!window.__releaseEditPreview);
      await page
        .getByRole("button", { name: "Cancel operation", exact: true })
        .click();
      await page.waitForFunction(() =>
        [
          ...document.querySelectorAll('[role="status"][aria-live="polite"]'),
        ].some(
          (el) =>
            el.checkVisibility() && el.textContent.includes("Preview stopped"),
        ),
      );
      assert.equal(await page.locator(".result-note").count(), 0);
      assert.equal(await page.evaluate(() => window.__previewMaximum), 1);
      await page.evaluate(() => {
        window.__holdEditPreview = false;
      });
      await chooseOption(page
        .getByRole("radiogroup", { name: "Rotation", exact: true }), "0");
      await page.getByRole("button", { name: "Before", exact: true }).click();
      if ((await page.locator(".tw-tray-toggle:visible").first().getAttribute("aria-expanded")) !== "true") await page.locator(".tw-tray-toggle:visible").first().click();
      await page.locator(".tw-tray.open .fm-row .fm-main").nth(1).click();
      await page.locator(".tw-tray-toggle:visible").first().click(); // give the canvas its room back
      await page
        .getByRole("button", { name: "Preview selected image", exact: true })
        .click();
      await page.waitForFunction(
        () =>
          window.__editRequests.length === 4 &&
          document.querySelector(".edit-preview-note"),
      );
      const secondTrial = await page.evaluate(() =>
        window.__editRequests.at(-1),
      );
      assert.equal(secondTrial.id, "second");
      assert.equal(
        secondTrial.options.name_index,
        2,
        "Trial numbering matches the selected image's batch position",
      );
      if ((await page.locator(".tw-tray-toggle:visible").first().getAttribute("aria-expanded")) !== "true") await page.locator(".tw-tray-toggle:visible").first().click();
      await page.locator(".tw-tray.open .fm-row .fm-main").nth(0).click();
      await page.locator(".tw-tray-toggle:visible").first().click();
      await chooseFormat(page, "PNG");
      const pngEffort = page.getByRole("radiogroup", {
        name: "PNG compression",
        exact: true,
      });
      await openAdvanced(page);
      await chooseOption(pngEffort, "high");
      await page
        .getByRole("button", { name: "Preview selected image", exact: true })
        .click();
      await page.waitForFunction(
        () =>
          window.__editRequests.length === 5 &&
          document.querySelector(".edit-preview-note"),
      );
      assert.equal(
        await page.evaluate(
          () => window.__editRequests.at(-1).options.png_compression,
        ),
        "high",
      );
      assert.equal(
        await page.evaluate(() => window.__editRequests.at(-1).format),
        "png",
      );
      if (process.env.FILEWIRL_CAPTURE_DIR)
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `png-${width}-${theme}.png`,
          ),
        });
      await chooseFormat(page, "WebP");
      assert.equal(
        await pngEffort.count(),
        0,
        "PNG compression is scoped to PNG output",
      );
      // The format list is searchable by extension and remembers recent choices.
      await page.getByRole("combobox", { name: "Output format", exact: true }).click();
      await page.getByRole("combobox", { name: "Search output format" }).fill("tif");
      assert.deepEqual(
        await page.locator(".choice-popup [role=option] .choice-text > span").allTextContents(),
        ["TIFF"],
      );
      await page.getByRole("combobox", { name: "Search output format" }).press("Escape");
      await chooseFormat(page, "AVIF");
      await page.getByRole("radiogroup", { name: "Quality" }).getByRole("radio", { name: "Custom" }).check();
      await page.getByRole("slider", { name: /^Quality/ }).waitFor();
      assert.equal(
        JSON.parse(await page.evaluate(() => localStorage.getItem("filewirl-recent-formats")))[0],
        "avif",
      );
      // Lossless JPEG XL has no quality setting to show.
      await chooseFormat(page, "JPEG XL");
      assert.equal(await page.getByRole("slider", { name: /quality/i }).count(), 0);
      // HEIC is offered where the browser reports macOS, with its own quality.
      if (/Mac/.test(await page.evaluate(() => navigator.userAgent))) {
        await chooseFormat(page, "HEIC");
        await page.getByRole("radiogroup", { name: "Quality" }).getByRole("radio", { name: "Custom" }).check();
        await page.getByRole("slider", { name: /^Quality/ }).waitFor();
      }
      await chooseFormat(page, "WebP");
      await chooseFormat(page, "ICO");
      const iconSizes = page.getByRole("textbox", {
        name: "Icon sizes",
        exact: true,
      });
      await iconSizes.fill("0");
      assert.equal(
        await page
          .getByRole("button", { name: "Update edit preview", exact: true })
          .isDisabled(),
        true,
      );
      await iconSizes.fill("16,32,64");
      await page
        .getByRole("button", { name: "Update edit preview", exact: true })
        .click();
      await page.waitForFunction(
        () =>
          window.__editRequests.length === 6 &&
          document
            .querySelector(".edit-preview-note")
            ?.textContent.includes("Preview only"),
      );
      const iconTrial = await page.evaluate(() => window.__editRequests.at(-1));
      assert.equal(iconTrial.format, "ico");
      assert.deepEqual(iconTrial.options.icon_sizes, [16, 32, 64]);
      assert.equal(iconTrial.options.allow_upscale, false);
      await page
        .getByRole("switch", { name: "Allow enlargement", exact: true })
        .check();
      await page
        .getByRole("button", { name: "Update edit preview", exact: true })
        .click();
      await page.waitForFunction(
        () =>
          window.__editRequests.length === 7 &&
          document
            .querySelector(".edit-preview-note")
            ?.textContent.includes("Preview only"),
      );
      assert.equal(
        await page.evaluate(
          () => window.__editRequests.at(-1).options.allow_upscale,
        ),
        true,
      );
      await page
        .getByRole("switch", { name: "Allow enlargement", exact: true })
        .uncheck();
      if (process.env.FILEWIRL_CAPTURE_DIR)
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `ico-${width}-${theme}.png`,
          ),
        });
      await chooseFormat(page, "WebP");
      await chooseFormat(page, "GIF");
      const gifAlpha = page.getByRole("combobox", {
        name: "GIF transparency",
        exact: true,
      });
      const gifCutoff = page.getByRole("spinbutton", {
        name: "Alpha cutoff",
        exact: true,
      });
      await gifCutoff.fill("0");
      assert(
        await page
          .getByRole("button", { name: "Update edit preview", exact: true })
          .isDisabled(),
      );
      await gifCutoff.fill("144");
      await page
        .getByRole("button", { name: "Update edit preview", exact: true })
        .click();
      await page.waitForFunction(
        () =>
          window.__editRequests.length === 8 &&
          document
            .querySelector(".edit-preview-note")
            ?.textContent.includes("Preview only"),
      );
      const gifTrial = await page.evaluate(() => window.__editRequests.at(-1));
      assert.equal(gifTrial.format, "gif");
      assert.deepEqual(gifTrial.options.gif_transparency, {
        mode: "threshold",
        cutoff: 144,
      });
      assert.deepEqual(gifTrial.options.icon_sizes, []);
      await chooseOption(gifAlpha, "matte");
      assert.equal(await gifCutoff.count(), 0);
      assert.equal(
        (await page.locator('input[type="color"]').count()) > 0,
        true,
      );
      await page.locator(".tw-panel-body").evaluate((element) => {
        element.scrollTop = 0;
      });
      if (process.env.FILEWIRL_CAPTURE_DIR)
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `gif-${width}-${theme}.png`,
          ),
        });
      await chooseOption(gifAlpha, "preserve");
      await page
        .getByRole("button", { name: "Update edit preview", exact: true })
        .click();
      await page.waitForFunction(
        () =>
          window.__editRequests.length === 9 &&
          document
            .querySelector(".edit-preview-note")
            ?.textContent.includes("Preview only"),
      );
      assert.deepEqual(
        await page.evaluate(
          () => window.__editRequests.at(-1).options.gif_transparency,
        ),
        { mode: "preserve" },
      );
      await chooseFormat(page, "WebP");
      assert.equal(await gifAlpha.count(), 0);
      await page.getByRole("button", { name: "Before", exact: true }).click();
      await page
        .getByRole("switch", { name: "Crop image", exact: true })
        .check();
      assert.equal(
        await page
          .getByRole("spinbutton", { name: "Crop width", exact: true })
          .inputValue(),
        "320",
      );
      assert.equal(
        await page
          .getByRole("spinbutton", { name: "Crop height", exact: true })
          .inputValue(),
        "240",
      );
      const field = (name) =>
        page.getByRole("spinbutton", { name, exact: true });
      await field("X").fill("280");
      /** Presses it and waits for the job it asks for: a preview being made is stopped first. */
      const start = async (button) => {
        const asked = await page.evaluate(() => window.__cropRequests.length);
        await button.click();
        await page.waitForFunction((n) => window.__cropRequests.length > n, asked);
      };
      const run = page.getByRole("button", {
        name: "Create 2 new copies",
        exact: true,
      });
      assert(await run.isDisabled(), "Crop must fit every selected file");
      await field("Crop width").fill("30");
      await field("Y").fill("20");
      await field("Crop height").fill("40");
      await start(run);
      assert.equal(
        await page.evaluate(
          () => window.__cropRequests[0].options.png_compression,
        ),
        null,
      );
      assert.deepEqual(
        await page.evaluate(() => window.__cropRequests[0].options.crop),
        { x: 280, y: 20, width: 30, height: 40 },
      );
      await page
        .getByRole("button", { name: "Reset crop", exact: true })
        .click();
      // A press on the box moves or resizes it, so drawing starts with the box out of the way.
      const boxAside = async () => {
        for (const [name, value] of [["Crop width", "4"], ["Crop height", "4"], ["X", "0"], ["Y", "0"]]) await field(name).fill(value);
        await page.keyboard.press("Tab");
      };
      await boxAside();
      const svg = page.locator(".crop-overlay");
      const cropPoints = async () => {
        await svg.scrollIntoViewIfNeeded();
        return svg.evaluate((svg, wholePixels) => {
          const matrix = svg.getScreenCTM();
          return [
            { x: 30, y: 40 },
            { x: 210, y: 180 },
          ].map((p) => {
            const point = svg.createSVGPoint();
            point.x = p.x;
            point.y = p.y;
            const q = point.matrixTransform(matrix);
            return { x: wholePixels?Math.round(q.x):q.x, y: wholePixels?Math.round(q.y):q.y };
          });
        },webkitRun);
      };
      assert.equal(await page.locator(".view-bar").isVisible(), await page.locator(".view-bar button:visible").count() > 0, "No empty bar above a picture being cropped");
      let points = await cropPoints();
      const canvas=await svg.boundingBox();
      assert(canvas.width>=200&&canvas.height>=200,"Short windows retain a usable crop canvas");
      // WebKit delivers integer mouse coordinates. At reduced preview scale a
      // screen pixel can span several source pixels; numeric fields stay exact.
      const pointerCrop=await svg.evaluate((svg,points)=>{
        const inverse=svg.getScreenCTM().inverse();
        const [a,b]=points.map(p=>{const q=svg.createSVGPoint();q.x=p.x;q.y=p.y;const local=q.matrixTransform(inverse);return {x:Math.round(local.x),y:Math.round(local.y)};});
        return {x:a.x,y:a.y,width:b.x-a.x,height:b.y-a.y};
      },points);
      await globalThis.__drawer.hide();
      await page.mouse.move(points[0].x, points[0].y);
      await page.mouse.down();
      await page.mouse.move(points[1].x, points[1].y, { steps: 8 });
      await page.mouse.up();
      await globalThis.__drawer.show();
      assert.equal(await chosenOption(field("X")), String(pointerCrop.x));
      assert.equal(await chosenOption(field("Y")), String(pointerCrop.y));
      assert.equal(await chosenOption(field("Crop width")), String(pointerCrop.width));
      assert.equal(await chosenOption(field("Crop height")), String(pointerCrop.height));
      await field("Crop width").focus();
      await page.keyboard.press("ArrowUp");
      assert.equal(await chosenOption(field("Crop width")), String(pointerCrop.width+1));
      await start(run);
      assert.deepEqual(
        await page.evaluate(() => window.__cropRequests.at(-1).options.crop),
        {...pointerCrop,width:pointerCrop.width+1},
      );
      await boxAside();
      points = await cropPoints();
      // CDP touch injection is Chromium-only; WebKit covers mouse/keyboard.
      if(!webkitRun) {
      const touch = await context.newCDPSession(page);
      await touch.send("Input.dispatchTouchEvent", {
        type: "touchStart",
        touchPoints: [{ x: points[0].x, y: points[0].y }],
      });
      await touch.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        touchPoints: [{ x: points[1].x, y: points[1].y }],
      });
      await touch.send("Input.dispatchTouchEvent", {
        type: "touchEnd",
        touchPoints: [],
      });
      assert.equal(await chosenOption(field("Crop width")), "180");
      assert.equal(await chosenOption(field("Crop height")), "140");
      await touch.send("Input.dispatchTouchEvent", {
        type: "touchStart",
        touchPoints: [{ x: points[0].x, y: points[0].y }],
      });
      await touch.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        touchPoints: [{ x: points[1].x - 10, y: points[1].y - 10 }],
      });
      await touch.send("Input.dispatchTouchEvent", {
        type: "touchCancel",
        touchPoints: [],
      });
      assert.equal(
        await chosenOption(field("Crop width")),
        "180",
        "Cancelled touch restores the prior crop",
      );
      assert.equal(await chosenOption(field("Crop height")), "140");
      await touch.detach();
      }
      const aspect = page.getByRole("radiogroup", {
        name: "Crop aspect",
        exact: true,
      });
      await chooseOption(aspect, "16:9");
      assert.equal(await chosenOption(field("Crop width")), "320");
      assert.equal(await chosenOption(field("Crop height")), "180");
      await field("Crop width").fill("144");
      await field("Crop width").press("Tab");
      assert.equal(await chosenOption(field("Crop height")), "81");
      await field("Crop width").focus();
      await page.keyboard.press("ArrowUp");
      await page.keyboard.press("Tab");
      assert.equal(await chosenOption(field("Crop width")), "160");
      assert.equal(await chosenOption(field("Crop height")), "90");

      await chooseOption(aspect, "1:1");
      points = await cropPoints();
      await globalThis.__drawer.hide();
      await page.mouse.move(points[0].x, points[0].y);
      await page.mouse.down();
      await page.mouse.move(points[1].x, points[1].y, { steps: 8 });
      await page.mouse.up();
      await globalThis.__drawer.show();
      assert.equal(
        await chosenOption(field("Crop width")),
        await chosenOption(field("Crop height")),
      );
      await start(run);
      const locked = await page.evaluate(
        () => window.__cropRequests.at(-1).options.crop,
      );
      assert.equal(locked.width, locked.height);
      await page
        .getByRole("button", { name: "Reset crop", exact: true })
        .click();
      assert.equal(await chosenOption(aspect), "free");

      await page
        .getByRole("switch", { name: "Crop image", exact: true })
        .uncheck();
      await page
        .getByRole("switch", { name: "Resize image", exact: true })
        .check();
      const method = page.getByRole("combobox", {
        name: "Resize method",
        exact: true,
      });
      await chooseOption(method, "percent");
      await field("Scale (%)").fill("50");
      await start(run);
      let options = await page.evaluate(
        () => window.__cropRequests.at(-1).options,
      );
      assert.equal(options.resize_percent, 50);
      assert.equal(options.width, null);
      assert.equal(options.height, null);
      assert.equal(options.keep_aspect, true);
      await field("Scale (%)").fill("200");
      assert(
        await run.isDisabled(),
        "Enlargement requires explicit permission",
      );
      await openAdvanced(page);
      await page
        .getByRole("switch", { name: "Allow enlargement", exact: true })
        .check();
      await start(run);
      assert.equal(
        await page.evaluate(
          () => window.__cropRequests.at(-1).options.allow_upscale,
        ),
        true,
      );
      await chooseOption(method, "exact");
      await page
        .getByRole("switch", { name: "Allow enlargement", exact: true })
        .uncheck();
      await field("Width (px)").fill("400");
      await field("Height (px)").fill("200");
      assert(
        await run.isDisabled(),
        "Exact resize must fit every selected source unless enlargement is enabled",
      );
      await field("Width (px)").fill("120");
      await field("Height (px)").fill("80");
      await start(run);
      options = await page.evaluate(() => window.__cropRequests.at(-1).options);
      assert.equal(options.width, 120);
      assert.equal(options.height, 80);
      assert.equal(options.keep_aspect, false);
      assert.equal(options.resize_percent, null);
      await chooseOption(method, "fit");
      await start(run);
      assert.equal(
        await page.evaluate(
          () => window.__cropRequests.at(-1).options.keep_aspect,
        ),
        true,
      );

      if (!(await page.getByRole("switch", { name: "Adjust colours", exact: true }).isVisible()))
        await page.getByText("More image edits", { exact: true }).click();
      await page
        .getByRole("switch", { name: "Adjust colours", exact: true })
        .check();
      await field("Exposure, exact value").fill("1.2");
      await field("Contrast, exact value").fill("-25");
      await field("Saturation, exact value").fill("40");
      await page
        .getByRole("switch", { name: "Grayscale", exact: true })
        .check();
      assert(await field("Saturation, exact value").isDisabled());
      await start(run);
      assert.deepEqual(
        await page.evaluate(
          () => window.__cropRequests.at(-1).options.adjustments,
        ),
        { grayscale: true, exposure: 12, contrast: -25, saturation: 40, sharpen: 0, denoise: 0, auto_levels: false, temperature: 0, tint: 0, vibrance: 0, highlights: 0, shadows: 0, sepia: 0 },
      );
      // The slider explains an impossible number and settles on the limit.
      await field("Exposure, exact value").fill("6");
      assert.equal(await field("Exposure, exact value").getAttribute("aria-invalid"), "true");
      await field("Exposure, exact value").press("Tab");
      assert.equal(await field("Exposure, exact value").inputValue(), "5");
      await page
        .getByRole("button", { name: "Reset adjustments", exact: true })
        .click();
      assert.equal(await field("Exposure, exact value").inputValue(), "0");
      assert(await run.isEnabled());
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `adjustments-${width}-${theme}.png`,
          ),
        });
      }
      const adjustmentAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        adjustmentAudit.violations.map((v) => v.id),
        [],
      );
      await page
        .getByRole("switch", { name: "Adjust colours", exact: true })
        .uncheck();
      await chooseFormat(page, "JPEG");
      await openAdvanced(page);
      await page.getByLabel("JPEG background, HEX").evaluate((input) => {
        input.value = "#804020";
        input.dispatchEvent(new Event("input", { bubbles: true }));
      });
      await start(run);
      assert.deepEqual(
        await page.evaluate(
          () => window.__cropRequests.at(-1).options.background,
        ),
        [128, 64, 32],
      );
      await chooseFormat(page, "WebP");
      await page
        .getByRole("switch", { name: "Canvas size", exact: true })
        .check();
      await field("Canvas width").fill("640");
      await field("Canvas height").fill("480");
      await chooseOption(page
        .getByRole("radiogroup", { name: "Image position", exact: true }), "bottom_right");
      await page
        .getByRole("switch", { name: "Add border", exact: true })
        .check();
      await field("Border width").fill("8");
      await start(run);
      const framed = await page.evaluate(
        () => window.__cropRequests.at(-1).options,
      );
      assert.deepEqual(framed.canvas, {
        width: 640,
        height: 480,
        anchor: "bottom_right",
        background: [255, 255, 255, 0],
      });
      assert.deepEqual(framed.border, {
        width: 8,
        colour: [255, 255, 255, 255],
      });
      await field("Canvas width").fill("0");
      assert(await run.isDisabled());
      await field("Canvas width").fill("640");
      const frameAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        frameAudit.violations.map((v) => v.id),
        [],
      );
      await page
        .getByRole("switch", { name: "Canvas size", exact: true })
        .uncheck();
      await page
        .getByRole("switch", { name: "Add border", exact: true })
        .uncheck();

      await page
        .getByRole("switch", { name: "Text watermark", exact: true })
        .check();
      assert(await run.isDisabled());
      await page
        .getByRole("textbox", { name: "Watermark text", exact: true })
        .fill("© Café\nPhoto");
      await field("Text size (px)").fill("24");
      await field("Text opacity, exact value").fill("50");
      await field("Text margin (px)").fill("4");
      await chooseOption(page
        .getByRole("radiogroup", { name: "Text position", exact: true }), "center");
      await start(run);
      assert.deepEqual(
        await page.evaluate(
          () => window.__cropRequests.at(-1).options.text_watermark,
        ),
        {
          text: "© Café\nPhoto",
          font_size: 24,
          opacity: 50,
          anchor: "center",
          margin: 4,
          colour: [255, 255, 255],
          layout: { angle: 0, repeat_gap: null },
        },
      );
      await field("Text opacity, exact value").fill("0");
      assert.equal(await field("Text opacity, exact value").getAttribute("aria-invalid"), "true");
      await field("Text opacity, exact value").fill("50");
      const watermarkAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        watermarkAudit.violations.map((v) => v.id),
        [],
      );
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `watermark-${width}-${theme}.png`,
          ),
        });
      }
      await page
        .getByRole("switch", { name: "Text watermark", exact: true })
        .uncheck();
      await page
        .getByRole("switch", { name: "Image watermark", exact: true })
        .check();
      assert(await run.isDisabled());
      await page
        .getByRole("button", { name: "Choose watermark image", exact: true })
        .click();
      await field("Image width, exact value").fill("30");
      await field("Image opacity, exact value").fill("60");
      await field("Image margin (px)").fill("8");
      await chooseOption(page
        .getByRole("radiogroup", { name: "Watermark position", exact: true }), "top_left");
      await page
        .getByRole("switch", {
          name: "Enlarge watermark if needed",
          exact: true,
        })
        .check();
      await start(run);
      const watermarkRequest = await page.evaluate(() =>
        window.__cropRequests.at(-1),
      );
      assert.equal(
        watermarkRequest.attachments.watermark_id,
        "watermark-token",
      );
      assert.deepEqual(watermarkRequest.options.image_watermark, {
        width_percent: 30,
        opacity: 60,
        anchor: "top_left",
        margin: 8,
        allow_upscale: true,
        layout: { angle: 0, repeat_gap: null },
      });
      assert(!JSON.stringify(watermarkRequest).includes("path"));
      await field("Image width, exact value").fill("0");
      assert.equal(await field("Image width, exact value").getAttribute("aria-invalid"), "true");
      await field("Image width, exact value").fill("30");
      const imageWatermarkAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        imageWatermarkAudit.violations.map((v) => ({
          id: v.id,
          nodes: v.nodes.map((n) => ({
            target: n.target,
            summary: n.failureSummary,
          })),
        })),
        [],
      );
      await page
        .getByRole("switch", { name: "Image watermark", exact: true })
        .uncheck();
      await page.getByText("Export options", { exact: true }).click();
      await chooseOption(page
        .getByRole("radiogroup", { name: "Save new files", exact: true }), "folder");
      assert.equal(
        await page
          .getByRole("button", {
            name: /^(Preview selected image|Update edit preview)$/,
          })
          .isEnabled(),
        true,
        "Preview does not require an export folder",
      );

      assert(await run.isDisabled());
      await page
        .getByRole("button", { name: "Choose output folder", exact: true })
        .click();
      await page
        .getByRole("switch", { name: "Custom filenames", exact: true })
        .check();
      await page
        .getByRole("textbox", { name: "Filename template", exact: true })
        .fill("{name}-{width}x{height}-{n}");
      await field("Start number").fill("3");
      await start(run);
      const namedRequest = await page.evaluate(() =>
        window.__cropRequests.at(-1),
      );
      assert.equal(
        namedRequest.attachments.output_directory_id,
        "output-folder-token",
      );
      assert.equal(
        namedRequest.options.name_template,
        "{name}-{width}x{height}-{n}",
      );
      assert.equal(namedRequest.options.name_index, 3);
      await page
        .getByRole("textbox", { name: "Filename template", exact: true })
        .fill("../escape");
      assert(await run.isDisabled());
      await page
        .getByRole("textbox", { name: "Filename template", exact: true })
        .fill("{unknown}");
      assert(await run.isDisabled());
      await page
        .getByRole("textbox", { name: "Filename template", exact: true })
        .fill("photo-{n}");
      await field("Start number").fill("1000000");
      assert(await run.isDisabled());
      await field("Start number").fill("3");
      const exportAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        exportAudit.violations.map((v) => ({
          id: v.id,
          nodes: v.nodes.map((n) => n.target),
        })),
        [],
      );
      await page
        .getByRole("switch", { name: "Custom filenames", exact: true })
        .uncheck();
      await chooseOption(page
        .getByRole("radiogroup", { name: "Save new files", exact: true }), "originals");
      await page.getByText("Colour palette", { exact: true }).click();
      await chooseOption(page
        .getByRole("combobox", { name: "Palette size", exact: true }), "8");
      await page
        .getByRole("button", { name: "Extract palette", exact: true })
        .click();
      await page.waitForFunction(() => window.__paletteRequests?.at(-1)?.colours === 8);
      const paletteRequest = await page.evaluate(() =>
        window.__paletteRequests.at(-1),
      );
      assert.equal(paletteRequest.id, "first");
      assert.equal(paletteRequest.colours, 8);
      assert.equal(
        await page
          .getByRole("textbox", { name: "Colour 1 hex", exact: true })
          .inputValue(),
        "#FF0000",
      );
      assert.equal(
        await page
          .getByRole("textbox", { name: "Colour 2 hex", exact: true })
          .inputValue(),
        "#0000FF",
      );
      const paletteAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        paletteAudit.violations.map((v) => ({
          id: v.id,
          nodes: v.nodes.map((n) => n.target),
        })),
        [],
      );
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `palette-${width}-${theme}.png`,
          ),
        });
      }
      await page.getByText("Colour palette", { exact: true }).click();
      await page.locator("summary").filter({hasText:/^Image metadata$/}).click();
      await page
        .getByRole("button", { name: "Inspect metadata", exact: true })
        .click();
      await soon(() => page.evaluate(() => window.__metadataRequests.at(-1).id),
        "first",
      );
      await soon(async () => (await page.getByRole("textbox", { name: "Image metadata fields", exact: true }).inputValue()).includes("Fixture Artist"), true);
      await page
          .getByText("GPS metadata is present.", { exact: false }).waitFor();
      await page
        .getByRole("switch", {
          name: "Keep artist, copyright and description",
          exact: true,
        })
        .check();
      await page
        .getByRole("switch", {
          name: "Keep capture dates and offsets",
          exact: true,
        })
        .check();
      await page.evaluate(() => (window.__comparisonResult = true));
      await start(run);
      const metadataRequest = await page.evaluate(() =>
        window.__cropRequests.at(-1),
      );
      assert.deepEqual(metadataRequest.options.metadata, {
        authorship: true,
        camera: false,
        capture_time: true,
        location: false,
      });
      await page
          .getByText("1 EXIF field retained", { exact: false }).waitFor();
      await chooseOption(page
        .getByRole("radiogroup", { name: "Inspect version", exact: true }), "saved");
      await page
        .getByRole("button", { name: "Inspect metadata", exact: true })
        .click();
      await soon(() => page.evaluate(() => window.__metadataRequests.at(-1).id),
        "saved-token",
      );
      await page
          .getByText("No GPS metadata found.", { exact: false }).waitFor();
      await chooseFormat(page, "BMP");
      assert(await run.isDisabled());
      await chooseFormat(page, "WebP");
      const metadataAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        metadataAudit.violations.map((v) => ({
          id: v.id,
          nodes: v.nodes.map((n) => n.target),
        })),
        [],
      );
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `metadata-${width}-${theme}.png`,
          ),
        });
      }
      await page
        .getByRole("switch", {
          name: "Keep artist, copyright and description",
          exact: true,
        })
        .uncheck();
      await page
        .getByRole("switch", {
          name: "Keep capture dates and offsets",
          exact: true,
        })
        .uncheck();
      await page.evaluate(() => (window.__comparisonResult = false));
      await start(run);
      await page.locator("summary").filter({hasText:/^Image metadata$/}).click();

      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `crop-${width}-${theme}.png`,
          ),
        });
      }
      const audit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        audit.violations.map((v) => ({
          id: v.id,
          targets: v.nodes.map((n) => n.target),
        })),
        [],
      );
      assert.equal(
        await page.evaluate(
          () => document.documentElement.scrollWidth > innerWidth,
        ),
        false,
      );
      assert.equal(
        await page.evaluate(
          () => document.documentElement.scrollHeight > innerHeight,
        ),
        false,
        "The docked workspace fills the window at every size: the page never scrolls, the settings and the preview scroll inside their own panes",
      );
      assert.equal(
        await page
          .locator(".rail")
          .evaluate((el) => Math.round(el.getBoundingClientRect().top)),
        0,
      );
      assert.deepEqual(errors, []);
      const drop = (update) =>
        page.evaluate(
          (update) => window.__dropUpdates.onmessage(update),
          update,
        );
      await drop({ state: "hover", count: 2 });
      await page
        .getByRole("region", { name: "File drop", exact: true })
        .waitFor();
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `drop-${width}-${theme}.png`,
          ),
        });
      }
      await drop({ state: "leave" });
      await page.locator(".native-drop").waitFor({ state: "hidden" });
      await drop({ state: "loading" });
      assert(
        await page
          .getByRole("button", { name: "Opening chooser…", exact: true })
          .isDisabled(),
      );
      await drop({ state: "failed", message: "Choose supported images." });
      assert.equal(
        await page.locator(".fm-row").count(),
        2,
        "An invalid drop must preserve the existing selection",
      );
      await drop({ state: "loading" });
      await page
        .getByRole("button", { name: "Cancel selection", exact: true })
        .click();
      await page.locator(".native-drop").waitFor({ state: "hidden" });
      assert.equal(await page.evaluate(() => window.__dropCancels), 1);
      assert.equal(await page.locator(".fm-row").count(), 2);
      await drop({ state: "loading" });
      await drop({
        state: "accepted",
        files: [
          {
            id: "native-drop-token",
            name: "dropped.png",
            info: {
              format: "png",
              width: 512,
              height: 512,
              bytes: 453240,
              alpha: true,
              icc: false,
              editable: true,
            },
          },
        ],
      });
      await page.getByText("dropped.png", { exact: true }).first().waitFor();
      await drop({
        state: "accepted",
        files: [
          {
            id: "profile-token",
            name: "profile.png",
            info: {
              format: "png",
              width: 512,
              height: 512,
              bytes: 453240,
              alpha: true,
              icc: true,
              editable: true,
            },
          },
        ],
      });
      const resizeToggle = page.getByRole("switch", {
        name: "Resize image",
        exact: true,
      });
      assert.equal(await resizeToggle.isEnabled(), true);
      await resizeToggle.check();
      await resizeToggle.uncheck();
      await chooseFormat(page, "BMP");
      const singleRun = page.getByRole("button", {
        name: "Create new copy",
        exact: true,
      });
      // BMP can't hold the profile: the colours are converted, and it says so.
      await page.getByText(/BMP can’t hold a photo’s colour profile/).waitFor();
      assert(await singleRun.isEnabled());
      await start(singleRun);
      assert.equal(
        await page.evaluate(
          () => window.__cropRequests.at(-1).options.colour_policy,
        ),
        "srgb",
      );
      await chooseFormat(page, "TIFF");
      await start(singleRun);
      assert.deepEqual(
        await page.evaluate(() => [window.__cropRequests.at(-1).format, window.__cropRequests.at(-1).options.colour_policy]),
        ["tiff", "preserve"],
      );
      await openAdvanced(page);
      await chooseOption(page
        .getByRole("radiogroup", { name: "Colour profile", exact: true }), "srgb");
      await start(singleRun);
      assert.equal(await page.evaluate(() => window.__cropRequests.at(-1).options.colour_policy), "srgb");
      await chooseOption(page
        .getByRole("radiogroup", { name: "Colour profile", exact: true }), "preserve");
      await chooseFormat(page, "WebP");

      await drop({
        state: "accepted",
        files: [
          {
            id: "unsupported-token",
            name: "unsupported.png",
            info: {
              format: "png",
              width: 512,
              height: 512,
              bytes: 453240,
              alpha: true,
              icc: true,
              editable: false,
            },
          },
        ],
      });
      assert.equal(await resizeToggle.isDisabled(), true);
      // A profile that can't be converted is still refused, with the reason beside the button.
      await chooseFormat(page, "BMP");
      assert(await singleRun.isDisabled());
      await page.getByText(/unsupported\.png has a colour profile that can’t be converted/).first().waitFor();
      await chooseFormat(page, "WebP");
      await drop({ state: "accepted", files: [{ id: "svg-token", name: "drawing.svg", info: { format: "svg", width: 40, height: 20, bytes: 350, alpha: true, icc: false, editable: true } }] });
      await page.locator(".svg-policy").waitFor();
      assert.match(await page.locator(".svg-policy").innerText(), /Filewirl Sans/);
      assert.equal(await page.getByRole("button", { name: "SVG", exact: true }).count(), 0);

      await drop({
        state: "accepted",
        files: [
          {
            id: "native-drop-token",
            name: "dropped.png",
            info: {
              format: "png",
              width: 512,
              height: 512,
              bytes: 453240,
              alpha: true,
              icc: false,
              editable: true,
            },
          },
        ],
      });

      assert.equal(await page.locator(".fm-row").count(), 1);
      assert.equal(
        await page
          .getByRole("switch", { name: "Crop image", exact: true })
          .isChecked(),
        false,
      );
      const droppedAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        droppedAudit.violations.map((v) => `${v.id} ${v.nodes.map((n) => n.target).join()}`),
        [],
      );
      await page.evaluate(() => {
        window.__comparisonResult = true;
      });
      await page
        .getByRole("button", { name: "Create new copy", exact: true })
        .click();
      const compare = page.getByRole("button", {
        name: "Compare",
        exact: true,
      });
      await compare.click();
      await page.locator(".comparison").waitFor();
      assert.equal(await compare.getAttribute("aria-pressed"), "true");
      assert.equal(await page.locator(".comparison figure").count(), 2);
      await page.getByRole("spinbutton",{name:"Zoom percentage"}).fill("200");
      await page.getByRole("spinbutton",{name:"Zoom percentage"}).press("Tab");
      // Twice the size each caption gives. A copy with the original's proportions
      // is drawn as large as the original, so the same places line up.
      await page.waitForFunction(() => {
        const sizes = [...document.querySelectorAll(".comparison figcaption span")].map((el) => el.textContent.match(/(\d+) × (\d+)/).slice(1).map(Number));
        const [first, second] = sizes, same = Math.abs((first[0] * second[1]) / (first[1] * second[0]) - 1) < 0.01;
        const expected = [first[0], same ? first[0] : second[0]];
        return [...document.querySelectorAll(".comparison .zoom-image")].every((image, i) => Math.abs(image.getBoundingClientRect().width - expected[i] * 2) < 1);
      });
      const zoomCompareAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        zoomCompareAudit.violations.map((violation) => violation.id),
        [],
      );
      await page.getByRole("button",{name:"Fit",exact:true}).evaluate((el) => el.click()); // the tablet drawer may cover the zoom bar

      assert.match(await page.locator(".comparison").innerText(), /512 × 512/);
      assert.match(await page.locator(".comparison").innerText(), /320 × 200/);
      // The comparison and the saved note give the same figure, properly rounded.
      const said = (text) => text.match(/(\d+)% smaller/)?.[1];
      assert.equal(said(await page.locator(".result-note").innerText()), "78");
      assert.equal(said(await page.locator(".comparison").innerText()), "78");
      await page.getByRole("button", { name: "Before", exact: true }).focus();
      await page.keyboard.press("Enter");
      assert.equal(await page.locator(".comparison").count(), 0);
      await page.getByRole("button", { name: "After", exact: true }).click();
      assert.equal(await page.locator(".image-stage img").count(), 1);
      await compare.focus();
      await page.keyboard.press("Enter");
      const comparisonAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        comparisonAudit.violations.map((v) => v.id),
        [],
      );
      assert.equal(
        await page.evaluate(
          () => document.documentElement.scrollHeight > innerHeight,
        ),
        false,
      );
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `comparison-${width}-${theme}.png`,
          ),
        });
      }
      const savedCount = await page.evaluate(
        () => window.__cropRequests.length,
      );
      await page
        .getByRole("button", { name: "Preview selected image", exact: true })
        .click();
      await page.waitForFunction(() =>
        document.querySelector(".edit-preview-note"),
      );
      assert.equal(
        await page.evaluate(() => window.__cropRequests.length),
        savedCount,
        "A trial preserves saved copies",
      );
      assert.equal(
        await page.locator(".result-note").count(),
        0,
        "Trial view never claims a saved result",
      );
      await page.getByRole("button", { name: "After", exact: true }).click();
      await page.locator(".result-note").filter({ hasText: /New copy saved/ }).waitFor();
      await page
        .getByRole("button", { name: "Edit preview", exact: true })
        .click();
      await page.getByRole("button", { name: "Compare", exact: true }).click();
      assert.equal(
        await page
          .locator('.comparison[aria-label="Original and edit preview"]')
          .count(),
        1,
      );
      await page.getByRole("button", { name: "After", exact: true }).click();
      await page.evaluate(() => {
        window.__comparisonBytes = 453240;
      });
      await page
        .getByRole("button", { name: "Create new copy", exact: true })
        .click();
      await page.locator(".result-note").filter({ hasText: /same size/ }).waitFor();
      await page.evaluate(() => {
        window.__comparisonBytes = 453241;
      });
      await page
        .getByRole("button", { name: "Create new copy", exact: true })
        .click();
      await page.locator(".result-note").filter({ hasText: /larger than the original/ }).waitFor();
      await page.evaluate(() => {
        window.__comparisonBytes = 453239;
      });
      await page
        .getByRole("button", { name: "Create new copy", exact: true })
        .click();
      await page.locator(".result-note").filter({ hasText: /less than 1% smaller/ }).waitFor();
      if (!(await page.locator(".theme-toggle").isVisible()))
        await openNavigation();
      await page.locator(".theme-toggle").click();
      await soon(() => page.evaluate(() => StudioAppearance.theme()), theme === "light" ? "dark" : "light");
      await page.reload();
      await page.waitForLoadState("networkidle");
      await soon(() => page.evaluate(() => StudioAppearance.theme()),
        theme === "light" ? "dark" : "light",
      );
      await selectWorkspace("Settings");
      await page.getByRole("button", { name: "Appearance", exact: true }).click();
      await page.getByRole("radiogroup", { name: "Theme", exact: true }).locator("label", { hasText: "System" }).click();
      await soon(() => page.evaluate(() => StudioAppearance.preference()),
        "system",
      );
      await page.emulateMedia({ reducedMotion: "no-preference" });
      await page.evaluate(() => {
        const start = document.startViewTransition.bind(document);
        window.__captures = 0;
        document.startViewTransition = (update) => {
          window.__captures++;
          return start(update);
        };
      });
      await openNavigation();
      await page.locator(".theme-toggle").click();
      await page.waitForFunction(() => window.__captures === 1);
      await page.waitForFunction(
        () =>
          !document.documentElement.classList.contains("appearance-capturing"),
      );
      await page.evaluate(() => {
        window.__inactive = true;
      });
      await page.locator(".theme-toggle").click();
      await page.waitForFunction(() =>
        document.documentElement.classList.contains("appearance-changing"),
      );
      assert.equal(
        await page.evaluate(() => window.__captures),
        1,
        "Inactive native views use the bounded fade",
      );
      await page.waitForFunction(
        () =>
          !document.documentElement.classList.contains("appearance-changing"),
      );
      await page.evaluate(() => {
        window.__focusError = true;
      });
      await page.locator(".theme-toggle").click();
      await page.waitForFunction(() =>
        document.documentElement.classList.contains("appearance-changing"),
      );
      assert.equal(await page.evaluate(() => window.__captures), 1);
      await page.waitForFunction(
        () =>
          !document.documentElement.classList.contains("appearance-changing"),
      );
      await page.emulateMedia({ reducedMotion: "reduce" });
      await selectWorkspace("Settings");
      await page.getByRole("button", { name: "Appearance", exact: true }).click();
      await page.getByRole("radiogroup", { name: "Theme", exact: true }).locator("label", { hasText: "System" }).click();
      await soon(() => page.evaluate(() => StudioAppearance.preference()),
        "system",
      );
      await selectWorkspace("Animation frames");
      await page
        .getByRole("button", { name: "Choose GIF", exact: true })
        .click();
      await page.locator(".tw-tray").getByText("motion.gif").first().waitFor();
      const frameNumber = page.getByRole("spinbutton", {
        name: "Frame number",
        exact: true,
      });
      const saveFrame = page.getByRole("button", {
        name: "Save selected frame as PNG",
        exact: true,
      });
      await frameNumber.fill("0");
      assert(await saveFrame.isDisabled());
      await frameNumber.fill("4");
      assert(await saveFrame.isDisabled());
      await frameNumber.fill("2");
      await page
        .getByAltText("Composited frame 2 of motion.gif", { exact: true })
        .waitFor();
      assert.deepEqual(
        await page.evaluate(() => window.__animationPreviews.at(-1)),
        { id: "animation-token", index: 1 },
      );
      await frameNumber.fill("3");
      await page
        .getByAltText("Composited frame 3 of motion.gif", { exact: true })
        .waitFor();
      await saveFrame.click();
      const revealFrame = page.getByRole("button", {
        name: "Show motion-frame-003.png in its folder",
        exact: true,
      });
      await revealFrame.waitFor();
      await revealFrame.click();
      await soon(() => page.evaluate(() => window.__revealed), "frame-token");
      const frameRequest = await page.evaluate(() =>
        window.__animationSaves.at(-1),
      );
      assert.equal(frameRequest.id, "animation-token");
      assert.equal(frameRequest.index, 2);
      assert(!JSON.stringify(frameRequest).includes("path"));
      const saveAllFrames = page.getByRole("button", {
        name: "Save all frames as PNG",
        exact: true,
      });
      await saveAllFrames.click();
      const revealGroup = page.getByRole("button", {
        name: "Show motion-frames in its folder",
        exact: true,
      });
      await revealGroup.waitFor();
      await revealGroup.click();
      await soon(() => page.evaluate(() => window.__revealed),
        "frames-token",
      );
      const groupRequest = await page.evaluate(() =>
        window.__folderSaves.at(-1),
      );
      assert.equal(groupRequest.id, "animation-token");
      assert(!("index" in groupRequest));
      assert(!JSON.stringify(groupRequest).includes("path"));
      const animationAudit = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
        .analyze();
      assert.deepEqual(
        animationAudit.violations.map((v) => v.id),
        [],
        JSON.stringify(
          animationAudit.violations.map((v) => ({
            id: v.id,
            nodes: v.nodes.map((n) => ({
              target: n.target,
              summary: n.failureSummary,
            })),
          })),
        ),
      );
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
      );
      await page.evaluate(() => window.scrollTo(0, 0));
      if (process.env.FILEWIRL_CAPTURE_DIR)
        await page.screenshot({
          path: resolve(
            process.env.FILEWIRL_CAPTURE_DIR,
            `animation-${width}-${theme}.png`,
          ),
          fullPage: true,
        });
      await page.evaluate(() => (window.__holdAnimation = true));
      await saveFrame.click();
      await page
        .getByRole("button", { name: "Cancel operation", exact: true })
        .click();
      await page.getByText("Stopped. Nothing was saved.", { exact: true }).first().waitFor();
      assert.equal(await page.getByRole("alert").filter({ hasText: /cancel/i }).count(), 0, "Cancelling is not a failure");
      assert.equal(
        await revealFrame.count(),
        1,
        "Cancellation retains completed frames",
      );
      await selectWorkspace("Images");
      assert.equal(await revealFrame.isVisible(), false);
      await selectWorkspace("Animation frames");
      assert(
        await revealFrame.isVisible(),
        "Completed frames stay available across workspace navigation",
      );
      assert(await revealGroup.isVisible());
      await page.evaluate(() => (window.__holdFrames = true));
      await saveAllFrames.click();
      await page
        .getByText("Validated 1 of 3 frames…", { exact: true })
        .waitFor();
      assert(
        await page
          .locator('#studio-navigation button[aria-label="Images"]')
          .isDisabled(),
      );
      await page
        .getByRole("button", { name: "Cancel operation", exact: true })
        .click();
      await page
        .getByText("Stopped. Nothing was saved.", { exact: true })
        .first()
        .waitFor();
      assert.equal(
        await revealGroup.count(),
        1,
        "Cancellation retains completed folders",
      );

      await selectWorkspace("Images");
      await page
        .getByRole("button", { name: "Choose images", exact: true })
        .click();
      await chooseOption(page
        .getByRole("radiogroup", { name: "Compression", exact: true }), "lossy");
      await page
        .getByRole("switch", { name: "Set a size limit", exact: true })
        .check();
      const byteLimit = page.getByRole("spinbutton", {
        name: "Maximum size",
        exact: true,
      });
      await byteLimit.fill("9.001");
      await openAdvanced(page);
      await page
        .getByRole("spinbutton", { name: "Minimum quality", exact: true })
        .fill("35");
      await page
        .getByRole("switch", {
          name: "Allow smaller dimensions",
          exact: true,
        })
        .check();
      await page
        .getByRole("button", { name: "Preview selected image", exact: true })
        .click();
      await page.waitForFunction(
        () => window.__editRequests.at(-1)?.options.target_bytes === 9001,
      );
      assert.equal(
        await page.evaluate(
          () => window.__editRequests.at(-1).options.min_quality,
        ),
        35,
      );
      assert.equal(
        await page.evaluate(
          () => window.__editRequests.at(-1).options.allow_downscale,
        ),
        true,
      );
      await byteLimit.fill("134217.729");
      assert(
        await page
          .getByRole("button", { name: "Create 2 new copies", exact: true })
          .isDisabled(),
      );
      await byteLimit.fill("0.001");
      assert(
        !(await page
          .getByRole("button", { name: "Create 2 new copies", exact: true })
          .isDisabled()),
      );
      await chooseFormat(page, "PNG");
      assert.equal(await byteLimit.count(), 0);
      await page
        .getByRole("button", { name: "Update edit preview", exact: true })
        .click();
      await page.waitForFunction(
        () => window.__editRequests.at(-1)?.format === "png",
      );
      assert.equal(
        await page.evaluate(
          () => window.__editRequests.at(-1).options.target_bytes,
        ),
        null,
      );
      if (width === 1160) {
        for (const size of [
          { width: 320, height: 568 },
          { width: 480, height: 480 },
          { width: 600, height: 720 },
          { width: 900, height: 580 },
          { width: 1920, height: 1080 },
          { width: 2560, height: 1440 },
        ]) {
          await page.setViewportSize(size);
          for (const key of ["1", "2", "3", "4"]) {
            await page.keyboard.press(`Control+${key}`);
            assert.equal(
              await page.evaluate(
                () => document.documentElement.scrollWidth > innerWidth,
              ),
              false,
              `Workspace ${key} overflows at ${size.width}px: ${await page.evaluate(() => [...document.querySelectorAll("body *")].filter((e) => e.getBoundingClientRect().right > innerWidth + 1 && getComputedStyle(e).position !== "fixed" && !e.closest(".tw-settings, .rail, .toaster")).slice(0, 6).map((e) => e.tagName + "." + String(e.className).slice(0, 40) + " " + Math.round(e.getBoundingClientRect().right)).join(" | "))}`,
            );
          }
          await page.keyboard.press("Control+2");
          if (
            process.env.FILEWIRL_CAPTURE_DIR &&
            [320, 900, 1920].includes(size.width)
          )
            await page.screenshot({
              path: resolve(
                process.env.FILEWIRL_CAPTURE_DIR,
                `responsive-${size.width}-${theme}.png`,
              ),
            });
        }
        await page.setViewportSize({ width: 480, height: 580 });
        // The palette opens over a narrow window and Escape returns focus to where it was.
        await page.getByRole("button", { name: "Expand sidebar", exact: true }).focus();
        await page.keyboard.press("Control+k");
        await page.getByRole("dialog", { name: "Search Filewirl" }).waitFor();
        await page.keyboard.press("Escape");
        await page.getByRole("dialog", { name: "Search Filewirl" }).waitFor({ state: "hidden" });
        assert.equal(
          await page
            .getByRole("button", { name: "Expand sidebar", exact: true })
            .evaluate((el) => el === document.activeElement),
          true,
          "Escape restores focus to where the user was",
        );
      }

      await selectWorkspace("All tools");
      const catalog=page.getByRole("region",{name:"Available tools"});
      await catalog.getByRole("button",{name:"Favourite Images to PDF",exact:true}).click();
      await collection("Favourites");
      assert.equal(await catalog.locator(".catalog-open").count(),1);
      await catalog.getByRole("button",{name:"Images to PDF",exact:true}).click();
      await page.getByRole("heading",{name:"Images to PDF",exact:true}).waitFor();
      await page.setViewportSize({ width, height: 850 }); // the narrow-window contracts were checked above
      const pdfSettings=page.getByRole("region",{name:"PDF settings"});
      await pdfSettings.or(page.getByRole("button",{name:"Choose images",exact:true})).first().waitFor();
      if(!(await pdfSettings.isVisible())) {
        if (await page.locator(".tw-settings-open:visible").first().isVisible()) await page.locator(".tw-settings-open:visible").first().click();
        else await page.getByRole("button",{name:"Choose images",exact:true}).click();
      }
      await page.getByRole("button",{name:"Create PDF",exact:true}).waitFor();
      await page.waitForFunction(()=>!!window.__pdfLayouts?.length && !document.querySelector('.tool-action-bar .primary')?.disabled);
      // Order is managed in the file strip: open it, switch to the list and drag a row.
      if (await page.locator(".tw-scrim:visible").count()) await page.keyboard.press("Escape");
      if (!(await page.locator(".fm-row:visible").first().isVisible())) await page.locator(".tw-tray-toggle:visible").first().click();
      await page.getByRole("button", { name: "List", exact: true }).click();
      const pdfItems=page.locator(".fm-row:visible");
      await pdfItems.nth(1).dragTo(pdfItems.nth(0));
      await page.waitForFunction(()=>window.__pdfLayouts.at(-1)?.items[0].id==="second");
      await page.getByRole("button",{name:"Move smaller.png later",exact:true}).click();
      await page.waitForFunction(()=>window.__pdfLayouts.at(-1)?.items[0].id!=="second");
      await page.getByRole("button",{name:"Move smaller.png earlier",exact:true}).click();
      await page.waitForFunction(()=>window.__pdfLayouts.at(-1)?.items[0].id==="second");
      await page.getByRole("button",{name:"Rotate smaller.png",exact:true}).click();
      await page.waitForFunction(()=>window.__pdfLayouts.at(-1)?.items[0].rotate===90);
      const margin=pdfSettings.getByRole("spinbutton",{name:"Margins (mm)",exact:true});
      await margin.fill("");
      assert(await page.getByRole("button",{name:"Create PDF",exact:true}).isDisabled());
      await margin.fill("12");
      await page.waitForFunction(()=>!!window.__pdfLayouts?.length && !document.querySelector('.tool-action-bar .primary')?.disabled);
      await page.getByRole("button",{name:"Create PDF",exact:true}).click();
      await page.getByRole("button",{name:/^Open PDF: /}).click();
      await soon(() => page.evaluate(()=>window.__opened),"pdf-token");
      await soon(() => page.evaluate(()=>window.__pdfSaves.at(-1).items[0].id),"second");
      await soon(() => page.evaluate(()=>window.__pdfSaves.at(-1).options.margin_mm),12);
      // The result stands in for the settings until the person goes back to them.
      assert.equal(await margin.count(),0);
      await page.getByRole("button",{name:"Change settings and run again",exact:true}).click();
      assert.equal(await margin.inputValue(),"12");
      await margin.fill("15");
      assert.equal(await page.getByRole("button",{name:/^Open PDF: /}).count(),0);
      assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
      assert.deepEqual((await new AxeBuilder({page}).withTags(["wcag2a","wcag2aa","wcag21aa"]).analyze()).violations.map(v=>v.id),[]);
      // New workspace contracts: history restores settings, intent search, resizing,
      // focused canvas and file removal/order. Processing remains covered above.
      await page.setViewportSize({width,height:850});
      await selectWorkspace("All tools");
      await collection("All tools");
      const intent=catalog.getByRole('searchbox');
      await intent.fill('Make image smaller');
      // Smaller can mean fewer bytes or fewer pixels: both tools, compression first.
      assert.deepEqual(await catalog.locator('.catalog-open').evaluateAll(b=>b.map(e=>e.getAttribute('aria-label'))),['Compress images','Resize images']);
      await catalog.getByRole('button',{name:'Compress images',exact:true}).click();
      await page.getByRole('heading',{name:'Compress images',exact:true,level:1}).waitFor();
      await page.getByRole('button',{name:'Go back',exact:true}).click();
      assert.equal(await chosenOption(intent),'Make image smaller');
      await page.getByRole('button',{name:'Go forward',exact:true}).click();
      await page.getByRole('heading',{name:'Compress images',exact:true,level:1}).waitFor();
      await page.getByRole('navigation',{name:'Location'}).getByRole('button',{name:'Images',exact:true}).click();
      await page.getByRole('button',{name:'Watermark images',exact:true}).click();
      await page.getByRole('textbox',{name:'Watermark text',exact:true}).fill('Keep my settings');
      await selectWorkspace('Settings');
      await page.getByRole('button',{name:'Go back',exact:true}).click();
      assert.equal(await page.getByRole('textbox',{name:'Watermark text',exact:true}).inputValue(),'Keep my settings');
      await page.getByRole('button',{name:'Export 2 images',exact:true}).waitFor();
      // Focus preview was folded into the settings edge toggle: hiding the settings gives the preview the full width.
      const settingsPane = page.getByRole('complementary', { name: 'Settings', exact: true });
      const settingsToggle = page.getByRole('button', { name: 'Hide settings', exact: true });
      await settingsToggle.click();
      await settingsPane.waitFor({ state: 'hidden' });
      assert(await page.locator('.tw-tray:visible').first().isVisible(), 'The file strip stays while settings are hidden');
      await page.getByRole('button', { name: 'Show settings', exact: true }).click();
      await settingsPane.waitFor();
      assert.equal(await page.getByRole('textbox', { name: 'Watermark text', exact: true }).inputValue(), 'Keep my settings');
      if(width>1100){
        const expand = page.getByRole('button', { name: 'Expand sidebar', exact: true });
        if (await expand.isVisible()) await expand.click();
        const handle=page.getByRole('separator',{name:'Navigation width',exact:true});
        await handle.focus();const before=Number(await handle.getAttribute('aria-valuenow'));
        await page.keyboard.press('ArrowRight');assert.equal(Number(await handle.getAttribute('aria-valuenow')),before+10);
        await handle.dblclick();assert.equal(await handle.getAttribute('aria-valuenow'),'216');
      }
      await page.getByRole('radiogroup',{name:'Text position',exact:true}).getByRole('radio',{name:'Top left',exact:true}).click();
      await page.keyboard.press('ArrowRight');
      assert.equal(await page.getByRole('radiogroup',{name:'Text position',exact:true}).getByRole('radio',{name:'Top centre',exact:true}).getAttribute('aria-checked'),'true');
      const picker=page.getByRole('combobox',{name:'Image tool',exact:true});
      await picker.click();
      await page.getByRole('combobox',{name:'Search image tool',exact:true}).fill('watermark');
      await page.waitForFunction(()=>document.querySelectorAll('[role=option]').length===1);
      assert.deepEqual((await new AxeBuilder({page}).withTags(['wcag2a','wcag2aa','wcag21aa']).analyze()).violations.map(v=>v.id),[]);
      await page.keyboard.press('Escape');
      assert(await picker.evaluate(el=>el===document.activeElement));
      // Editing tools preview by themselves after a change; there is no button to press.
      assert.equal(await page.getByRole('button',{name:/Preview selected image|Update edit preview/}).count(),0);
      await page.evaluate(()=>window.__sameSizePreview=true);
      const changeText=async(value)=>{
        const asked=await page.evaluate(()=>window.__editRequests.length);
        await page.getByRole('spinbutton',{name:'Text opacity, exact value',exact:true}).evaluate((el,v)=>{el.value=v;el.dispatchEvent(new Event('input',{bubbles:true}));},value);
        await page.waitForFunction(n=>window.__editRequests.length>n,asked);
      };
      await changeText('71');
      await page.getByText('Preview only. Nothing saved.').waitFor();
      await page.getByRole('button',{name:'Compare',exact:true}).click();
      await page.getByRole('button',{name:'Divider',exact:true}).click();
      await page.getByRole('slider',{name:'Divider',exact:true}).press('End');
      for(const key of ['PageDown','PageDown','ArrowLeft','ArrowLeft','ArrowLeft','ArrowLeft','ArrowLeft']) await page.keyboard.press(key);
      assert.equal(await page.locator('.wipe-line').count(),1);
      await page.waitForFunction(()=>document.querySelector('.preview-canvas img')?.getBoundingClientRect().width>1);
      assert.equal(await page.locator('.preview-canvas img').nth(1).evaluate(el=>el.style.clipPath),'inset(0px 0px 0px 75%)');
      await page.getByRole('button',{name:'Side by side',exact:true}).click();
      {
        // Deterministic: the fit value moving (a layout change) while the user is typing must not
        // rewrite the box under them. A stale "59" once turned a typed 175 into 59175 (shown as 800).
        const box=page.getByRole('spinbutton',{name:'Zoom percentage',exact:true});
        await box.focus();
        await box.evaluate(e=>e.select());
        await page.keyboard.press('Delete');
        await page.keyboard.type('1');
        const vp=page.viewportSize();
        await page.setViewportSize({width:vp.width-120,height:vp.height});
        await page.waitForTimeout(250);
        await page.keyboard.type('75');
        const got=await box.inputValue(); assert.equal(got,'175','typing survives a fit change in the middle of editing (got '+got+')');
        await page.setViewportSize(vp);
        await box.press('Tab');
        await page.waitForTimeout(100);
      }
      await page.getByRole('spinbutton',{name:'Zoom percentage',exact:true}).fill('175');
      await page.getByRole('spinbutton',{name:'Zoom percentage',exact:true}).press('Tab');
      {
        const shown=await page.getByRole('spinbutton',{name:'Zoom percentage',exact:true}).inputValue();
        if(shown!=='175'){
          console.log('ZOOM DIAGNOSIS: shown',shown,'range',await page.getByRole('slider',{name:'Preview zoom',exact:true}).inputValue().catch(()=>'n/a'));
          console.log('now',await page.evaluate(()=>Math.round(performance.now())),'events',JSON.stringify(await page.evaluate(()=>window.__events.slice(-30))));
        }
        assert.equal(shown,'175');
      }
      // The file strip is the manager: open it as a list, select with the checkbox and shift, reorder and remove.
      if (!(await page.locator('.fm-row:visible').first().isVisible())) await page.locator('.tw-tray-toggle:visible').first().click();
      await page.getByRole('button', { name: 'List', exact: true }).click();
      const ordering=page.locator('.fm-row:visible .fm-text strong');
      const activeFile = page.locator('.fm-row:visible').filter({ hasText: 'earth.png' });
      const earthMark = page.getByRole('checkbox', { name: 'Select earth.png', exact: true });
      const smallerMark = page.getByRole('checkbox', { name: 'Select smaller.png', exact: true });
      await earthMark.check();
      await smallerMark.click({ modifiers: ['Shift'] });
      assert(await earthMark.isChecked());
      assert(await smallerMark.isChecked());
      await page.getByRole('button', { name: 'Clear selection', exact: true }).click();
      assert.equal(await activeFile.getAttribute('aria-current'), 'true');
      await page.getByRole('button',{name:'Move smaller.png earlier',exact:true}).click();
      assert.equal(await ordering.first().textContent(),'smaller.png');
      await page.getByRole('checkbox',{name:'Select smaller.png',exact:true}).check();
      await page.getByRole('button',{name:'Remove from task',exact:true}).click();
      assert.equal(await ordering.count(),1);
      assert.equal(await ordering.first().textContent(),'earth.png');
      assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
      assert.deepEqual((await new AxeBuilder({page}).withTags(['wcag2a','wcag2aa','wcag21aa']).analyze()).violations.map(v=>v.id),[]);
      if(process.env.FILEWIRL_CAPTURE_DIR)await page.screenshot({path:resolve(process.env.FILEWIRL_CAPTURE_DIR,`workspace-new-${width}-${theme}.png`)});
      // A preview that finishes while the user has chosen a zoom must not take that zoom back.
      // The stub holds the preview open, so the order of events is fixed: no delays, no retries.
      {
        const zoomBox=page.getByRole('spinbutton',{name:'Zoom percentage',exact:true});
        await page.evaluate(()=>{window.__holdEditPreview=true;});
        await changeText('72');
        await page.waitForFunction(()=>!!window.__releaseEditPreview);
        await zoomBox.fill('150');
        await zoomBox.press('Tab');
        assert.equal(await zoomBox.inputValue(),'150');
        await page.evaluate(()=>{window.__holdEditPreview=false;window.__releaseEditPreview();});
        await page.waitForFunction(()=>[...document.querySelectorAll('[role="status"]')].some(el=>el.checkVisibility()&&el.textContent.includes('Edit preview ready')));
        assert.equal(await zoomBox.inputValue(),'150',"A finished preview keeps the zoom the user chose while it was running");
        // With no zoom chosen meanwhile, a new preview still opens fitted.
        const fitButton = page.getByRole('button',{name:'Fit',exact:true});
        await fitButton.evaluate((el) => el.click()); // the tablet drawer may cover the zoom bar
        await zoomBox.focus();
        await zoomBox.press('Tab');
        assert.equal(await fitButton.getAttribute('aria-pressed'), 'true', 'Visiting the zoom field preserves Fit');
        await zoomBox.fill('');
        await zoomBox.press('Tab');
        assert.equal(await fitButton.getAttribute('aria-pressed'), 'true', 'Clearing a draft leaves the current zoom in place');
        await changeText('73');
        await page.waitForFunction(()=>window.__previewActive===0);
        assert.equal(await page.getByRole('button',{name:'Fit',exact:true}).getAttribute('class').then(c=>/active/.test(c||'')),true);
      }
      // Blur and redact: areas are drawn per image on the original and travel with each request.
      {
        // The file strip is closed while drawing so the picture keeps its place.
        if (await page.locator('.fm-row:visible').first().isVisible()) await page.locator('.tw-tray-toggle:visible').first().click();
        await page.getByRole("combobox", { name: "Image tool", exact: true }).click();
        await page.getByRole("option", { name: "Blur and redact", exact: true }).click();
        const overlay = page.locator(".redact-overlay");
        await overlay.waitFor();
        const run = page.getByRole("button", { name: "Export image", exact: true });
        assert(await run.isDisabled(), "Redaction needs at least one area");
        await page.getByText("Draw at least one area to continue.", { exact: true }).waitFor();
        await overlay.evaluate((el) => el.scrollIntoView({ block: "center" })); // centred, clear of the sticky action bar
        const screen = (x, y) => overlay.evaluate((svg, [x, y]) => {
          const q = new DOMPoint(x, y).matrixTransform(svg.getScreenCTM());
          return { x: q.x, y: q.y };
        }, [x, y]);
        // Let the picture and the panels settle (the tray just closed) before measuring where to drag.
        await page.waitForFunction(() => [...document.querySelectorAll('.image-stage img')].every((i) => i.complete && i.naturalWidth > 0));
        await still(() => screen(40, 40), 500);
        const from = await screen(40, 40), to = await screen(200, 160);
        await globalThis.__drawer.hide();
        await page.mouse.move(from.x, from.y);
        await page.mouse.down();
        // The preview can shift while the drag starts (status lines appear); aim at the image point, not at a fixed pixel.
        for (let step = 1; step <= 6; step++) {
          const now = await screen(40 + (160 * step) / 6, 40 + (120 * step) / 6);
          await page.mouse.move(now.x, now.y);
        }
        await page.mouse.up();
        await globalThis.__drawer.show();
        await page.getByText("1 area in this image", { exact: true }).waitFor();
        const drawn = await page.evaluate(() => document.querySelectorAll(".redact-overlay rect[stroke]").length);
        assert.equal(drawn, 1);
        // A click without a drag does not add an area.
        const empty = await screen(280, 200);
        await globalThis.__drawer.hide();
        await page.mouse.click(empty.x, empty.y);
        await globalThis.__drawer.show();
        await page.getByText("1 area in this image", { exact: true }).waitFor();
        await page.getByRole("button", { name: "Add area", exact: true }).click();
        await page.getByText("2 areas in this image", { exact: true }).waitFor();
        // Another one goes beside it, not on top of it, where nobody would see it.
        await page.getByRole("button", { name: "Add area", exact: true }).click();
        await page.getByText("3 areas in this image", { exact: true }).waitFor();
        const places = await page.locator(".redact-overlay rect[stroke]").evaluateAll((all) => all.map((r) => `${r.getAttribute("x")},${r.getAttribute("y")}`));
        assert.equal(new Set(places).size, 3, `areas lie on top of each other: ${places.join(" ")}`);
        await page.getByRole("button", { name: "Remove area 3", exact: true }).click();
        await page.getByRole("button", { name: "Remove area 2", exact: true }).click();
        await page.getByText("1 area in this image", { exact: true }).waitFor();
        // Select by clicking, nudge with the keyboard.
        const box = () => page.locator(".redact-overlay rect[stroke]").first().evaluate((r) => [+r.getAttribute("x"), +r.getAttribute("y")]);
        const [startX, startY] = await box();
        assert(Math.abs(startX - 40) <= 4 && Math.abs(startY - 40) <= 4, `${startX},${startY}`);
        await overlay.evaluate((el) => el.scrollIntoView({ block: "center" })); // centred, clear of the sticky action bar
        const inside = await screen(100, 100);
        await globalThis.__drawer.hide();
        await page.mouse.click(inside.x, inside.y);
        await globalThis.__drawer.show();
        await page.keyboard.press("ArrowRight");
        await page.keyboard.press("Shift+ArrowDown");
        await page.locator(".redact-style", { hasText: "Blur" }).click();
        assert(await page.getByRole("radio", { name: /^Blur/ }).isChecked());
        assert(!(await run.isDisabled()));
        await page.getByRole("button", { name: /Preview selected image|Update edit preview/ }).click();
        await page.waitForFunction(() => window.__editRequests.at(-1)?.options.redactions?.length === 1);
        const previewed = await page.evaluate(() => window.__editRequests.at(-1).options.redactions[0]);
        assert.equal(previewed.style, "blur");
        assert.equal(previewed.strength, 50);
        assert.equal(previewed.x, startX + 1);
        assert.equal(previewed.y, startY + 10);
        assert(previewed.width >= 150 && previewed.height >= 110, JSON.stringify(previewed));
        await start(run);
        await page.waitForFunction(() => window.__cropRequests.at(-1)?.attachments?.redactions);
        const job = await page.evaluate(() => window.__cropRequests.at(-1));
        assert.deepEqual(job.options.redactions, []);
        assert.equal(Object.values(job.attachments.redactions).flat().length, 1);
        assert.equal(Object.keys(job.attachments.redactions)[0], job.ids[0]);
        const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
        assert.deepEqual(found.map((v) => v.id), [], JSON.stringify(found.map((v) => v.nodes.map((n) => [n.target, n.failureSummary]))));
        await page.getByRole("combobox", { name: "Image tool", exact: true }).click();
        await page.getByRole("option", { name: "Full image editor", exact: true }).click();
        // The full editor keeps the areas, behind its own switch.
        const hide = page.getByRole("switch", { name: "Blur or hide areas", exact: true });
        assert(await hide.isChecked());
        await hide.uncheck();
        assert.equal(await overlay.count(), 0);
      }
      // PDF page tools: documents are opaque ids, edits become page runs, and every mode saves through one verified command.
      {
        const axe = async () => { const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations; assert.deepEqual(found.map((v) => v.id), [], JSON.stringify(found.map((v) => v.nodes.map((n) => [n.target, n.failureSummary])))); };
        const noOverflow = async () => assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
        const lastSave = () => page.evaluate(() => window.__pdfCalls.filter(([c]) => c === "save_pdf").at(-1)[1]);
        await selectWorkspace("PDF");
        await page.getByRole("heading", { name: "PDF tools", exact: true, level: 1 }).waitFor();
        await page.getByRole("button", { name: /^Organise PDF pages/ }).click();
        await page.getByRole("heading", { name: "Organise PDF pages", exact: true, level: 1 }).waitFor();
        await page.getByRole("button", { name: "Choose PDFs", exact: true }).click();
        await page.getByText("locked.pdf is protected", { exact: true }).waitFor();
        await page.getByText("notes.txt: Only PDF files open here.", { exact: true }).waitFor();
        const pages = page.getByRole("list", { name: "Pages in output order" });
        assert.equal(await pages.getByRole("listitem").count(), 6);
        // Real page pictures are drawn lazily in small batches.
        await pages.getByRole("listitem").last().scrollIntoViewIfNeeded();
        await page.waitForFunction(() => document.querySelectorAll(".pdf-pages .pdf-paper img").length === 6);
        assert(await page.evaluate(() => window.__pdfDrawn.every((r) => r.pages.length <= 8 && r.maxEdge === 240)));
        await pages.getByRole("button", { name: "Page 2: source page 2 of report.pdf, PDF label ii, A4", exact: true }).click();
        await page.getByRole("button", { name: "Rotate right", exact: true }).click();
        await pages.getByRole("button", { name: "Move page 1 later", exact: true }).first().click();
        await pages.getByRole("button", { name: "Remove page 4", exact: true }).click();
        assert.equal(await page.getByRole("textbox", { name: "Select pages by number" }).inputValue(), "1");
        await pages.getByRole("button", { name: /^Page 1: source page 2 .* PDF label ii/ }).waitFor();
        await axe();
        await noOverflow();
        await page.getByRole("button", { name: "Save PDF", exact: true }).click();
        await page.getByText("report-edited.pdf ready. Originals unchanged.").waitFor();
        assert.deepEqual((await lastSave()).pages, [
          { document: "pdf-a", first: 2, last: 2, rotate: 90 },
          { document: "pdf-a", first: 1, last: 1, rotate: 0 },
          { document: "pdf-a", first: 3, last: 3, rotate: 0 },
          { document: "pdf-b", first: 1, last: 2, rotate: 0 },
        ]);
        assert(!JSON.stringify(await lastSave()).includes("/"), "PDF requests carry ids, not paths");
        // A search request selects pages for review; nothing is removed until the user acts.
        await page.keyboard.press("Control+k");
        await page.getByRole("dialog", { name: "Search Filewirl" }).getByRole("combobox").fill("delete pages 2 to 3");
        await page.keyboard.press("Enter");
        await page.getByRole("heading", { name: "Organise PDF pages", exact: true, level: 1 }).waitFor();
        await page.waitForFunction(() => document.querySelectorAll('.pdf-pages [aria-pressed="true"]').length === 2);
        assert.equal(await pages.getByRole("listitem").count(), 5);
        // Undo and redo the last edit, then drag the last page to the front.
        await page.getByRole("button", { name: "Undo", exact: true }).click();
        assert.equal(await pages.getByRole("listitem").count(), 6);
        assert.equal(await page.getByRole("textbox", { name: "Select pages by number" }).inputValue(), "1");
        assert.equal(await page.locator(".tw-result:visible").count(), 0);
        await page.keyboard.press(process.platform === "darwin" ? "Meta+Shift+z" : "Control+Shift+z");
        assert.equal(await pages.getByRole("listitem").count(), 5);
        const lastPage = pages.getByRole("button", { name: /^Page 5:/ });
        await lastPage.scrollIntoViewIfNeeded();
        const from = await lastPage.boundingBox();
        const to = await pages.getByRole("button", { name: /^Page 1:/ }).boundingBox();
        const visible = await pages.boundingBox();
        const fromY = Math.min(from.y + from.height / 2, visible.y + visible.height - 15);
        const toY = Math.max(to.y + 12, visible.y + 9);
        await page.mouse.move(from.x + from.width / 2, fromY);
        await page.mouse.down();
        await page.mouse.move(from.x + from.width / 2 - 20, fromY, { steps: 3 });
        await page.mouse.move(to.x + 8, toY, { steps: 6 });
        await page.locator(".pdf-page-card.insert-before").first().evaluate((el) => {
          if (el.dataset.index !== "0") throw Error("Expected to drop before the first page");
        });
        await page.locator(".pdf-page-card.insert-before").first().waitFor();
        await page.mouse.up();
        await pages.getByRole("button", { name: /^Page 1: source page 2 of appendix\.pdf/ }).waitFor();
        await page.getByRole("button", { name: "Undo", exact: true }).click();
        await pages.getByRole("button", { name: /^Page 1: source page 2 of report\.pdf/ }).waitFor();
        // A closer look at one page, with keyboard paging.
        await pages.getByRole("button", { name: /^Page 3:/ }).dblclick();
        const preview = page.getByRole("dialog", { name: "Page 3 preview" });
        await preview.waitFor();
        await page.keyboard.press("ArrowRight");
        await page.getByRole("dialog", { name: "Page 4 preview" }).waitFor();
        await axe();
        await page.keyboard.press("Escape");
        await preview.waitFor({ state: "detached" });
        assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")?.startsWith("Page 3:")), true);
        const tools = page.getByRole("group", { name: "Page tools" });
        const trayToggle = page.locator(".tw-tray-toggle:visible").first();
        const openPdfFiles = async () => {
          if (await trayToggle.getAttribute("aria-expanded") === "false") await trayToggle.click();
          await page.locator(".fm-row:visible").first().waitFor();
        };
        // The file strip opens into the file manager and closes again; the settings dock hides and returns.
        assert.equal(await page.locator(".fm-row:visible").count(), 0);
        await trayToggle.click();
        await page.locator(".fm-row:visible").first().waitFor();
        assert.equal(await page.locator(".fm-row:visible").count(), 2);
        await trayToggle.click();
        await page.locator(".fm-row").first().waitFor({ state: "hidden" });
        // Page tools keep their settings docked beside the board (no hide handle on this layout).
        await page.getByRole("region", { name: "PDF settings", exact: true }).waitFor();
        await page.getByRole("button", { name: "Larger page thumbnails" }).click();
        assert(await page.getByRole("button", { name: "Larger page thumbnails" }).isDisabled());
        await page.getByRole("button", { name: "Smaller page thumbnails" }).click();
        if (process.env.FILEWIRL_CAPTURE_DIR) {
          await page.screenshot({ path: resolve(process.env.FILEWIRL_CAPTURE_DIR, `pdf-organise-${width}-${theme}.png`) });
        }
        // Switch tools from the breadcrumb; the same documents stay chosen.
        const switchTool = async (name) => {
          await page.getByRole("combobox", { name: "PDF tool" }).click();
          await page.getByRole("option", { name, exact: true }).click();
          await page.getByRole("heading", { name, exact: true, level: 1 }).waitFor();
        };
        await switchTool("Merge PDFs");
        await openPdfFiles();
        await page.getByRole("button", { name: "Move appendix.pdf earlier", exact: true }).click();
        await page.getByRole("button", { name: "Merge PDFs", exact: true }).click();
        await page.getByRole("status").getByText("ready", { exact: false }).waitFor();
        assert.deepEqual((await lastSave()).pages.map((r) => [r.document, r.first, r.last]), [["pdf-b", 1, 2], ["pdf-a", 1, 4]]);
        await switchTool("Split PDF");
        await openPdfFiles();
        await page.getByRole("button", { name: "Preview report.pdf", exact: true }).click();
        await page.getByRole("radio", { name: "Ranges" }).check();
        await page.getByRole("textbox", { name: "Ranges" }).fill("1-2, 9");
        await page.getByText("“9” is outside pages 1–4.").waitFor();
        assert(await page.getByRole("button", { name: "Split PDF", exact: true }).isDisabled());
        await page.getByRole("textbox", { name: "Ranges" }).fill("1-2, 3-");
        assert.equal(await page.getByRole("list", { name: "Files that will be created" }).getByRole("listitem").count(), 2);
        await axe();
        await page.getByRole("button", { name: "Split PDF", exact: true }).click();
        await page.getByRole("button", { name: /^Open folder: / }).waitFor().catch(async (error) => {
          // Seen once in CI and not explained: say what the app was doing.
          const state = await page.evaluate(() => ({ calls: window.__pdfCalls.slice(-6), settings: document.querySelector(".pdf-settings")?.innerText, bar: document.querySelector(".tool-action-bar")?.innerText, alerts: [...document.querySelectorAll("[role=alert], [role=status]")].map((e) => e.innerText) }));
          throw new Error(`${error.message}\nThe Split PDF result did not appear: ${JSON.stringify(state)}`);
        });
        assert.deepEqual((await lastSave()).split, { kind: "ranges", ranges: [[1, 2], [3, 4]] });
        // PDF to images: format, resolution and pages become one export request.
        await switchTool("PDF to images");
        await page.getByText("1,240 × 1,755 px", { exact: false }).waitFor();
        await page.getByRole("radiogroup", { name: "Resolution" }).getByRole("radio", { name: "High" }).check();
        await page.getByText("2,480 × 3,509 px", { exact: false }).waitFor();
        await page.getByRole("radio", { name: "JPEG", exact: true }).check();
        await openAdvanced(page);
        await page.getByRole("slider", { name: "Quality" }).fill("75");
        await page.getByRole("radio", { name: "Choose pages" }).check();
        await page.getByRole("textbox", { name: "Pages", exact: true }).fill("2-3, 9");
        await page.getByText("“9” is outside pages 1–4.").waitFor();
        await page.getByRole("textbox", { name: "Pages", exact: true }).fill("2-3, 2");
        await axe();
        await noOverflow();
        await page.getByRole("button", { name: "Save 2 images", exact: true }).click();
        await page.getByText("4 images ready. Originals unchanged.").waitFor();
        assert.deepEqual((await lastSave()).export, { format: "jpeg", dpi: 300, quality: 75, pages: [[2, 3], [2, 2]] });
        assert.equal((await lastSave()).mode, "images");
        await switchTool("Extract PDF pages");
        assert(await page.getByRole("button", { name: "Extract pages", exact: true }).isDisabled());
        await page.getByRole("textbox", { name: "Select pages by number" }).fill("2-3");
        await page.getByRole("textbox", { name: "Select pages by number" }).press("Enter");
        await page.getByRole("button", { name: "Extract 2 pages", exact: true }).click();
        await page.getByRole("status").getByText("ready", { exact: false }).waitFor();
        assert.deepEqual((await lastSave()).pages, [{ document: "pdf-a", first: 2, last: 3, rotate: 0 }]);
        await switchTool("PDF properties");
        assert.equal(await page.getByRole("textbox", { name: "Title" }).inputValue(), "Quarterly report");
        await page.getByRole("radio", { name: "Remove all" }).check();
        await page.getByRole("button", { name: "Save PDF", exact: true }).click();
        await page.getByRole("status").getByText("ready", { exact: false }).waitFor();
        assert.deepEqual((await lastSave()).options.metadata, { kind: "remove" });
        await axe();
        await noOverflow();
        // Compression levels and the before/after comparison.
        await switchTool("Compress PDF");
        await page.getByRole("radio", { name: /^Smallest/ }).check();
        await page.getByRole("button", { name: "Compress PDF", exact: true }).click();
        await page.getByText("63% smaller", { exact: false }).waitFor();
        assert.deepEqual((await lastSave()).options.images, { quality: 50, max_edge: 1400 });
        assert.equal((await lastSave()).options.name, "report-compressed");
        await axe();
        // The stamp preview places its mark with the engine's maths (pdf_stamp.rs).
        let onPage = 1;
        const stamped = { waitFor: () => page.locator(`[data-page="${onPage}"] .pdf-marks text`).waitFor(), evaluate: (f) => page.locator(`[data-page="${onPage}"] .pdf-marks text`).evaluate(f), count: () => page.locator(`[data-page="${onPage}"] .pdf-marks text`).count() };
        const pageField = (n) => page.waitForFunction((n) => document.querySelector(".pager input")?.value === n, String(n));
        const mark = () => stamped.evaluate((t) => {
          const [x, y, angle] = t.getAttribute("transform").match(/-?[\d.]+/g).map(Number);
          const [, , w, h] = t.ownerSVGElement.getAttribute("viewBox").split(" ").map(Number);
          return { x, y, angle, w, h, text: t.textContent, width: Number(t.getAttribute("textLength")), size: Number(t.getAttribute("font-size")), opacity: Number(t.getAttribute("fill-opacity")) };
        });
        const near = (a, b) => assert(Math.abs(a - b) < 0.01, `${a} != ${b}`);
        await switchTool("Watermark PDF");
        await stamped.waitFor();
        let at = await mark();
        const turn = (at.angle * Math.PI) / 180;
        near(turn, -Math.atan2(at.h, at.w));
        // The middle of the turned text sits on the middle of the page.
        near(at.x + (Math.cos(turn) * at.width) / 2 + Math.sin(turn) * at.size * 0.35, at.w / 2);
        near(at.y + (Math.sin(turn) * at.width) / 2 - Math.cos(turn) * at.size * 0.35, at.h / 2);
        near(at.opacity, 0.25);
        await chooseOption(page.getByRole("radiogroup", { name: "Position", exact: true }), "top_left");
        assert(await page.getByRole("radio", { name: "Diagonal", exact: true }).isDisabled());
        at = await mark();
        assert.deepEqual([at.x, at.y, at.angle], [28, 28 + at.size * 0.75, 0]);
        await page.getByRole("radio", { name: "Choose pages" }).check();
        await page.getByRole("textbox", { name: "Pages", exact: true }).fill("3");
        await pageField(3);
        await page.getByRole("button", { name: "Previous page" }).click();
        await pageField(2);
        onPage = 2;
        await page.locator('[data-page="2"]').getByText("This page isn't watermarked.", { exact: true }).waitFor();
        assert.equal(await stamped.count(), 0);
        await axe();
        await noOverflow();
        await switchTool("Add page numbers");
        await chooseOption(page.getByRole("combobox", { name: "Style", exact: true }), "Page {n} of {total}");
        await chooseOption(page.getByRole("radiogroup", { name: "Position", exact: true }), "bottom_right");
        await page.getByRole("spinbutton", { name: "Start at" }).fill("5");
        await page.getByRole("switch", { name: "Don’t number the first page" }).check();
        // The watermark preview was left on page 2, the first one numbered here.
        await pageField(2);
        at = await mark();
        assert.equal(at.text, "Page 5 of 7");
        near(at.x, at.w - 28 - at.width);
        near(at.y, at.h - 28);
        assert(at.w > at.h, "page 2 of the double is landscape");
        await page.getByRole("spinbutton", { name: "Start at" }).fill("");
        await page.getByText("Start numbering at a number from 0 to 999,999,999.", { exact: true }).waitFor();
        await page.getByRole("spinbutton", { name: "Start at" }).fill("5");
        await axe();
        await noOverflow();
        await page.getByRole("button", { name: "Add page numbers", exact: true }).click();
        await page.getByRole("status").getByText("ready", { exact: false }).waitFor();
        assert.deepEqual((await lastSave()).options.stamp, { page_numbers: { position: "bottom_right", format: "Page {n} of {total}", size: 11, start: 5, skip_first: true, color: [0, 0, 0] } });
        // Protect asks for a confirmed password and never echoes it back.
        await switchTool("Protect PDF");
        await page.getByLabel("Password", { exact: true }).fill("open sesame");
        await page.getByLabel("Confirm", { exact: true }).fill("open sesam");
        await page.getByText("The passwords don't match.", { exact: true }).waitFor();
        await page.getByLabel("Confirm", { exact: true }).fill("open sesame");
        await page.getByRole("button", { name: "Protect PDF", exact: true }).click();
        await page.getByText("Password protected", { exact: false }).waitFor();
        assert.equal((await lastSave()).options.protect.password, "open sesame");
        assert.equal(await chosenOption(page.getByLabel("Password", { exact: true })), "");
        // Unlock opens a protected file with the password the user enters.
        await switchTool("Unlock PDF");
        await page.getByText("This PDF has no password to remove.", { exact: true }).waitFor();
        const secret = page.getByLabel("Password for locked.pdf", { exact: true });
        await secret.fill("wrong");
        await page.getByRole("button", { name: "Open", exact: true }).click();
        await page.getByText("That password doesn't open this PDF.", { exact: true }).waitFor();
        await secret.fill("secret");
        await page.getByRole("button", { name: "Open", exact: true }).click();
        await page.getByText("locked.pdf is open.", { exact: true }).waitFor();
        await page.getByRole("button", { name: "Save unlocked copy", exact: true }).click();
        await page.getByRole("status").getByText("ready", { exact: false }).waitFor();
        assert.equal((await lastSave()).pages[0].document, "pdf-c");
        assert.equal((await lastSave()).options.name, "locked-unlocked");
        await axe();
        await noOverflow();
        await page.getByRole("button", { name: "Remove appendix.pdf", exact: true }).click();
        await soon(() => page.evaluate(() => window.__pdfDocs.length), 2);
        await switchTool("Organise PDF pages");
        const positions = page.getByRole("textbox", { name: "Select pages by number" });
        await positions.fill("1–3");
        await positions.press("Enter");
        await page.getByRole("button", { name: "Remove", exact: true }).click();
        await page.getByRole("button", { name: "Add files", exact: true }).click();
        await pages.getByRole("button", { name: /^Page 5: source page 2 of appendix[.]pdf/ }).waitFor();
        assert.equal(await pages.getByRole("listitem").count(), 5, "Adding a PDF cannot restore deleted pages from an existing PDF");
        assert.equal(await pages.getByRole("button", { name: /of report[.]pdf/ }).count(), 0);
        // Image tools never offer PDF tools for images.
        assert.equal(await page.evaluate(() => window.__pdfCalls.some(([c]) => c === "compatible_image_tools")), false);
      }
      // Local history: completed jobs are recorded without session tokens and can be reopened, repeated and removed.
      {
        const recorded = await page.evaluate(() => window.__historyCalls.filter(([c]) => c === "history_record").map(([, a]) => a.record));
        assert(recorded.length >= 1);
        assert(recorded.every((r) => r.settings === null || (r.settings.outputFolder === null && r.settings.watermarkImage === null)));
        assert(recorded.every((r) => !JSON.stringify(r).includes("/")) , "history record must not carry paths");
        await page.evaluate(() => { window.__historyView.entries.unshift({ id: "seed", at_ms: Date.now() - 86400000 * 3, operation: "compress", title: "Compress images", files: 2, failed: 0, cancelled: false, input_formats: ["png"], output_formats: ["webp"], input_bytes: 4000, output_bytes: 1000, folder: "Pictures", outputs: [{ name: "beach.webp", bytes: 600, width: 10, height: 10, available: true }, { name: "dune.webp", bytes: 400, width: 10, height: 10, available: false }], settings: { format: "jpeg", quality: 61 } }); });
        await page.evaluate(() => { window.__historyView.entries.unshift({ id: "sheet", at_ms: Date.now() - 86400000 * 3, operation: "combine", title: "Combine images", files: 3, failed: 0, cancelled: false, input_formats: ["png"], output_formats: ["png"], input_bytes: 40000, output_bytes: 9000, folder: "Pictures", outputs: [{ name: "sheet.png", bytes: 9000, width: 900, height: 300, available: true }], settings: null }); });
        await selectWorkspace("History");
        await page.getByRole("heading", { name: "History", exact: true, level: 1 }).waitFor();
        const historyRegion = page.getByRole("region", { name: "History" });
        await historyRegion.getByText("beach.webp", { exact: false }).waitFor();
        await historyRegion.getByText("75% smaller").first().waitFor();
        // Making one image from several reports the inputs, never a size saving.
        await historyRegion.getByRole("searchbox", { name: "Search history" }).fill("sheet");
        await historyRegion.getByText("sheet.png", { exact: false }).waitFor();
        const sheetText = await historyRegion.locator(".history-entry").first().innerText();
        assert.match(sheetText, /3 files → 1 file/);
        assert.doesNotMatch(sheetText, /smaller/);
        await historyRegion.getByRole("searchbox", { name: "Search history" }).fill("beach");
        assert.equal(await historyRegion.locator(".history-entry").count(), 1);
        // Details list every result with its own Open and Show buttons.
        const details = historyRegion.getByRole("complementary", { name: "Compress images details" });
        if (!(await details.isVisible())) await historyRegion.locator(".history-row").first().click();
        await details.getByText("Settings used").waitFor();
        await details.getByText("dune.webp", { exact: false }).waitFor();
        await details.getByRole("button", { name: "Show beach.webp in folder", exact: true }).click();
        await soon(() => page.evaluate(() => window.__historyCalls.at(-1)), ["history_reveal", { id: "seed", index: 0 }]);
        assert.deepEqual((await new AxeBuilder({page}).withTags(['wcag2a','wcag2aa','wcag21aa']).analyze()).violations.map(v=>v.id),[]);
        assert.deepEqual(await misnamed(page), []);
        await historyRegion.getByRole("button", { name: "Use again: Compress images, with the same settings", exact: true }).click();
        await page.getByRole("heading", { name: "Compress images", exact: true, level: 1 }).waitFor();
        await selectWorkspace("History");
        await historyRegion.getByRole("searchbox", { name: "Search history" }).fill("beach");
        if (!(await details.isVisible())) await historyRegion.locator(".history-row").first().click();
        await details.getByRole("button", { name: "Remove from history", exact: true }).click();
        await historyRegion.getByText("No history matches these filters.").waitFor();
        await historyRegion.getByRole("searchbox", { name: "Search history" }).fill("");
        await historyRegion.getByText("History settings", { exact: true }).click();
        await historyRegion.getByRole("button", { name: "Clear history", exact: true }).click();
        await historyRegion.getByRole("button", { name: "Click again to clear all", exact: true }).click();
        await historyRegion.getByRole("heading", { name: "Nothing here yet" }).waitFor();
        if (!(await historyRegion.getByRole("checkbox", { name: "Keep history" }).isVisible())) await historyRegion.getByText("History settings", { exact: true }).click();
        await historyRegion.getByRole("checkbox", { name: "Keep history" }).uncheck();
        await historyRegion.getByRole("heading", { name: "History is off" }).waitFor();
        assert.equal(await page.evaluate(() => window.__historyView.enabled), false);
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
      }
      await context.close();
      console.log(
        `✓ ${webkitRun?"WebKit mouse/keyboard":"Chromium mouse/keyboard/touch"} ${width}px ${theme}: crop/resize/drop controls, thumbnails, bounded previews, zoom/pan, edit trials/cancellation, PNG effort/ICO/GIF controls, animation frame/folder extraction/progress/cancellation, saved comparison, sizes, catalog favourites, PDF order/rotation/settings/export, keyboard, appearance and accessibility`,
      );
    }
} finally {
  await browser?.close();
  await new Promise((r) => server.close(r));
}
