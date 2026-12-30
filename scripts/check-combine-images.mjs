// Combine images UI contract with IPC doubles. The engine geometry is real:
// layouts come from the built CLI, so the preview is checked against the
// same cells the writer uses.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { execFileSync } from "node:child_process";
import { readFile, stat, mkdir } from "node:fs/promises";
import { resolve, extname, sep, join } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const engine = resolve(process.env.FILEWIRL_ENGINE ?? resolve(root, "target/debug/filewirl"));
// Without the engine every layout call fails inside the page and the run only
// reports a missing element 30 seconds later, so stop here and say why.
try {
  execFileSync(engine, ["combine-layout", "--help"], { stdio: "pipe" });
} catch (cause) {
  throw Error(`This check needs the Filewirl CLI at ${engine}. Build it with "cargo build -p filewirl-cli" or set FILEWIRL_ENGINE.`, { cause });
}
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

// Real engine geometry for the dimensions the doubles advertise.
const dims = { a: [640, 480], b: [300, 600], c: [500, 500] };
const layoutFor = (ids, options) => {
  const json = execFileSync(engine, ["combine-layout", "--dimensions", ids.map((id) => dims[id].join("x")).join(","), "--options", JSON.stringify(options)], { encoding: "utf8" });
  return JSON.parse(json);
};

let browser;
try {
  const webkitRun = process.env.FILEWIRL_TEST_BROWSER === "webkit";
  browser = await (webkitRun ? webkit : chromium).launch({ headless: true });
  for (const width of [1280, 900, 390])
    for (const theme of ["light", "dark"]) {
      const context = await browser.newContext({ viewport: { width, height: width < 600 ? 800 : 860 }, colorScheme: theme, reducedMotion: "reduce" });
      await context.exposeFunction("__layout", (ids, options) => layoutFor(ids, options));
      await context.addInitScript(({ preview }) => {
        const file = (id, name, width, height) => ({ id, name, info: { format: "png", width, height, bytes: 1000, alpha: true, icc: false, editable: true } });
        window.__picked = [file("a", "beach.png", 640, 480), file("b", "tower.png", 300, 600), file("c", "forest.png", 500, 500)];
        try { localStorage.setItem("filewirl-welcomed-v1", "yes"); } catch {}
        window.__TAURI_INTERNALS__ = {
          metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
          transformCallback: () => 1,
          unregisterCallback: () => {},
          invoke: async (command, args) => {
            (window.__calls ??= []).push([command, args]);
            if (command === "subscribe_image_drop") { window.__dropUpdates = args.updates; return null; }
            if (command === "enable_image_drop") { window.__drop = args; return null; }
            if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
            if (command === "choose_images") return { files: window.__picked, skipped: [] };
            if (command === "compatible_image_tools") return ["convert", "combine", "images-pdf"];
            if (command === "preview_image") return preview;
            if (command === "combine_layout") return window.__layout(args.ids, args.options);
            if (command === "combine_images") {
              (window.__saves ??= []).push(args);
              args.progress.onmessage({ stage: "placing", completed: 1, total: args.ids.length });
              if (window.__hold) { await new Promise((r) => (window.__release = r)); throw "Cancelled. Your originals are unchanged."; }
              return { id: "out", name: "beach-combined.png", width: 1200, height: 500, images: args.ids.length, bytes: 345000 };
            }
            if (command === "cancel_job") { window.__cancelled = true; window.__release?.(); return null; }
            if (command === "choose_output_directory") return { id: "dir", name: "Exports" };
            if (command.startsWith("history_")) {
              if (command === "history_record") (window.__history ??= []).push(args.record);
              return command === "history_list" ? { enabled: true, retention_days: 90, available: true, entries: [] } : true;
            }
            if (command === "utility_selection") return [];
            if (command === "animation_selection") return null;
            return null;
          },
        };
      }, { preview });
      const page = await context.newPage(), errors = [];
      page.on("pageerror", (e) => errors.push(e.message));
      await page.goto(base);
      await page.waitForLoadState("networkidle");
      // Discover the tool through Home search, as a user would.
      await page.getByRole("heading", { name: "What would you like to do?", exact: true }).waitFor();
      const search = page.getByRole("combobox", { name: "Find the right tool" });
      const firstOption = async () => (await page.getByRole("option").first().textContent()).trim();
      // Understood requests: a format pair shows its setting; planned work explains itself.
      await search.fill("png to jpg");
      assert.match(await firstOption(), /^Convert images.*To JPG/);
      await search.fill("remove background from photo");
      assert.match(await page.locator(".search-notice").textContent(), /Background removal/);
      await search.fill("compres below 200 kb");
      assert.match(await firstOption(), /^Compress images.*Target 200 KB/);
      // Arrow keys move through results; Escape clears the request.
      await search.press("ArrowDown");
      await search.press("Escape");
      assert.equal(await search.inputValue(), "");
      await search.fill("stitch photos side by side");
      assert.match(await firstOption(), /^Combine images.*Side by side/);
      await page.getByRole("option", { name: /^Combine images/ }).click();
      await page.getByRole("heading", { name: "Combine images", exact: true }).waitFor();
      assert.equal(await page.getByRole("button", { name: "Choose images", exact: true }).isVisible(), true);
      await page.getByRole("button", { name: "Choose images", exact: true }).click();
      // The files live in the shared tray; below 981px the settings are a drawer.
      await page.locator(".tw-tray-toggle").click();
      const list = page.locator(".fm-row");
      const orderOf = () => list.evaluateAll((els) => els.map((e) => e.dataset.id));
      const drawer = page.locator(".tw-settings-open:visible");
      const openSettings = async () => { if (await drawer.count() && !(await page.locator(".tw-scrim").count())) await drawer.click(); };
      const closeSettings = async () => { if (await page.locator(".tw-scrim").count()) await page.keyboard.press("Escape"); };
      await list.nth(2).waitFor();
      assert.equal(await list.count(), 3);
      // Drops add to the selection while combining.
      assert.equal((await page.evaluate(() => window.__drop)).append, true);
      // The preview cells follow the engine's geometry exactly.
      const sheetOf = () => page.evaluate(() => { const call = window.__calls.filter((c) => c[0] === "combine_layout").at(-1); return call && window.__layout(call[1].ids, call[1].options); });
      await page.locator(".combine-cell img").nth(2).waitFor();
      let sheet = await sheetOf();
      const cells = await page.locator(".combine-cell").evaluateAll((els) => els.map((e) => [parseFloat(e.style.left), parseFloat(e.style.top), parseFloat(e.style.width), parseFloat(e.style.height)]));
      assert.deepEqual(cells, sheet.cells.map((c) => [c.x, c.y, c.width, c.height]));
      assert.match(await page.locator(".combine-dimensions").textContent(), new RegExp(`${sheet.width.toLocaleString("en-US")} × ${sheet.height.toLocaleString("en-US")}`));
      // The fitted sheet always has a size, even with the file list open on a short screen.
      assert.ok(parseInt(await page.locator(".combine-zoom output").textContent()) >= 2, "the sheet shrank to nothing");
      // Keyboard reordering and removal.
      await page.locator('.fm-row[data-id="a"]').focus();
      await page.keyboard.press("Alt+ArrowDown");
      assert.deepEqual(await orderOf(), ["b", "a", "c"]);
      // Focus follows the moved picture, so the next Alt+arrow moves it again.
      await page.waitForFunction(() => document.activeElement?.closest("[data-id]")?.dataset.id === "a");
      await page.getByRole("button", { name: "Remove forest.png", exact: true }).click({ force: true });
      assert.equal(await list.count(), 2);
      await page.getByRole("button", { name: /^Restore 1 removed$/ }).click();
      assert.equal(await list.count(), 3);
      // Pointer drag: move the last image to the top.
      if (width >= 900) {
        await page.locator('.fm-row[data-id="c"] .fm-main').dragTo(page.locator('.fm-row[data-id="b"]'), { targetPosition: { x: 10, y: 4 } });
        assert.deepEqual(await orderOf(), ["c", "b", "a"]);
      }
      await page.locator(".tw-tray-toggle").click();
      await openSettings();
      // Contact sheet: grid with labels in the preview.
      await page.locator(".combine-presets label", { hasText: "Contact sheet" }).click();
      await page.locator(".combine-label").first().waitFor();
      assert.equal(await page.locator(".combine-label").count(), 3);
      sheet = await sheetOf();
      assert.equal(sheet.label_height > 0, true);
      assert.equal(await page.locator(".combine-cell").count(), sheet.cells.length);
      // Transparent background, refused for JPEG.
      await page.getByRole("button", { name: "Transparent background", exact: true }).click();
      assert.equal(await page.locator(".combine-viewport.checker").count(), 1);
      await page.locator('.segmented label', { hasText: "JPEG" }).click();
      assert.equal(await page.getByRole("button", { name: "Transparent background", exact: true }).isDisabled(), true);
      assert.equal(await page.locator(".combine-viewport.checker").count(), 0);
      await page.getByRole("slider", { name: /^Quality/ }).waitFor();
      // Zoom: buttons, keyboard and fit.
      await closeSettings();
      await page.getByRole("button", { name: "100%", exact: true }).click();
      assert.equal(await page.locator(".combine-zoom output").textContent(), "100%");
      await page.locator(".combine-viewport").focus();
      await page.keyboard.press("Minus");
      assert.equal(await page.locator(".combine-zoom output").textContent(), "80%");
      await page.keyboard.press("Digit0");
      assert.equal(await page.getByRole("button", { name: "Fit", exact: true }).getAttribute("aria-pressed"), "true");
      await openSettings();
      // Advanced stays collapsed until asked for.
      assert.equal(await page.locator("details.edit-disclosure").evaluate((d) => d.open), false);
      await page.locator("details.edit-disclosure summary").click();
      await page.getByRole("radiogroup", { name: "Alignment" }).waitFor();
      // Accessibility of the full workspace.
      const audit = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
      assert.deepEqual(audit.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(" | ")}`), []);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({ path: join(process.env.FILEWIRL_CAPTURE_DIR, `combine-${width}-${theme}.png`) });
      }
      // Export, History and cancellation.
      await closeSettings();
      await page.getByRole("button", { name: "Combine 3 images", exact: true }).click();
      // The result comes into view by itself, also where the settings are a drawer.
      await page.locator(".combine-saved").waitFor();
      const saved = await page.evaluate(() => window.__saves.at(-1));
      assert.deepEqual(saved.ids, width >= 900 ? ["c", "b", "a"] : ["b", "a", "c"]);
      assert.equal(saved.options.layout, "grid");
      assert.equal(saved.options.labels, true);
      assert.equal(saved.options.format, "jpeg");
      await page.waitForFunction(() => window.__history?.length);
      const record = await page.evaluate(() => window.__history.at(-1));
      assert.equal(record.operation, "combine");
      assert.equal(record.outputs[0].width, 1200);
      await page.evaluate(() => (window.__hold = true));
      await page.locator('.segmented label', { hasText: "PNG" }).click();
      await page.getByRole("button", { name: "Combine 3 images", exact: true }).waitFor();
      await page.waitForFunction(() => !document.querySelector(".tool-action-bar button.primary").disabled);
      await closeSettings();
      await page.getByRole("button", { name: "Combine 3 images", exact: true }).click();
      await page.getByRole("button", { name: "Cancel", exact: true }).click();
      // Cancelling is a choice: it is said plainly, and nothing calls it a failure.
      await page.getByText("Stopped. Nothing was saved.").first().waitFor();
      assert.equal(await page.getByRole("alert").filter({ hasText: /cancel/i }).count(), 0);
      assert.equal(await page.evaluate(() => window.__cancelled), true);
      // Settings are remembered locally for next time.
      assert.equal(JSON.parse(await page.evaluate(() => localStorage.getItem("filewirl-combine-settings"))).layout, "grid");
      assert.deepEqual(errors, []);
      await context.close();
    }
  console.log("Combine images workspace contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
