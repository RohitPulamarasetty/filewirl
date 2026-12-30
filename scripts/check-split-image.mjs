// Split image UI contract with IPC doubles. Tile geometry is real: plans come
// from the built CLI, so the preview is checked against the tiles the writer cuts.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { execFileSync } from "node:child_process";
import { readFile, stat, mkdir } from "node:fs/promises";
import { resolve, extname, sep, join } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { soon } from "./ui-wait.mjs";
const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const engine = resolve(process.env.FILEWIRL_ENGINE ?? resolve(root, "target/debug/filewirl"));
// Without the engine every layout call fails inside the page and the run only
// reports a missing element 30 seconds later, so stop here and say why.
try {
  execFileSync(engine, ["split-layout", "--help"], { stdio: "pipe" });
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

const dims = { a: [1001, 640], b: [400, 400] };
const planFor = (id, options) => {
  try {
    return JSON.parse(execFileSync(engine, ["split-layout", "--dimensions", dims[id].join("x"), "--options", JSON.stringify(options)], { encoding: "utf8" }));
  } catch (e) {
    throw JSON.parse(e.stdout).message;
  }
};

let browser;
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  for (const width of [1280, 900, 390])
    for (const theme of ["light", "dark"]) {
      const context = await browser.newContext({ viewport: { width, height: width < 600 ? 800 : 860 }, colorScheme: theme, reducedMotion: "reduce" });
      await context.exposeFunction("__plan", (id, options) => planFor(id, options));
      await context.addInitScript(({ preview }) => {
        const file = (id, name, width, height) => ({ id, name, info: { format: "png", width, height, bytes: 1000, alpha: true, icc: false, editable: true } });
        window.__picked = [file("a", "poster.png", 1001, 640), file("b", "logo.png", 400, 400)];
        try { localStorage.setItem("filewirl-welcomed-v1", "yes"); } catch {}
        window.__TAURI_INTERNALS__ = {
          metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
          transformCallback: () => 1,
          unregisterCallback: () => {},
          invoke: async (command, args) => {
            (window.__calls ??= []).push([command, args]);
            if (command === "subscribe_image_drop") return null;
            if (command === "enable_image_drop") { window.__drop = args; return null; }
            if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
            if (command === "choose_images") return { files: window.__picked, skipped: [] };
            if (command === "compatible_image_tools") return ["convert", "split", "combine"];
            if (command === "preview_image") return preview;
            if (command === "split_layout") return window.__plan(args.id, args.options);
            if (command === "split_image") {
              (window.__saves ??= []).push(args);
              args.progress.onmessage({ stage: "writing", completed: 1, total: 4 });
              if (window.__hold) { await new Promise((r) => (window.__release = r)); throw "Cancelled. Your original is unchanged."; }
              return { id: "out", name: "poster-tiles", tiles: 9, columns: 3, rows: 3, bytes: 456000 };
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
      await page.getByRole("heading", { name: "What would you like to do?", exact: true }).waitFor();
      // Found from an everyday request, with the grid it asked for.
      await page.getByRole("combobox", { name: "Find the right tool" }).fill("cut photo into 9 squares");
      assert.match((await page.getByRole("option").first().textContent()).trim(), /^Split image.*3 × 3 grid/);
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { name: "Split image", exact: true }).waitFor();
      await page.getByRole("button", { name: "Choose image", exact: true }).click();
      // The understood 3 × 3 grid, drawn from the engine's own plan.
      await page.locator(".split-tile").nth(8).waitFor();
      // Below 981px the settings are a drawer: open it to reach them, close it to reach the footer.
      const drawer = page.locator(".tw-settings-open:visible");
      const openSettings = async () => { if (await drawer.count() && !(await page.locator(".tw-scrim").count())) await drawer.click(); };
      const closeSettings = async () => { if (await page.locator(".tw-scrim").count()) await page.keyboard.press("Escape"); };
      await openSettings();
      const planOf = () => page.evaluate(() => { const call = window.__calls.filter((c) => c[0] === "split_layout").at(-1); return window.__plan(call[1].id, call[1].options); });
      const drawn = async () => {
        const zoom = await page.locator(".split-stage").evaluate((e, w) => parseFloat(e.style.width) / w, (await planOf()).width);
        return page.locator(".split-tile").evaluateAll((els, z) => els.map((e) => ["left", "top", "width", "height"].map((k) => Math.round(parseFloat(e.style[k]) / z))), zoom);
      };
      let plan = await planOf();
      assert.deepEqual(await drawn(), plan.tiles.map((t) => [t.x, t.y, t.width, t.height]));
      // A preset grid, with the uneven remainder shown honestly.
      await page.getByRole("button", { name: "3 × 3", exact: true }).click();
      await page.getByRole("button", { name: "Split into 9 tiles", exact: true }).waitFor();
      plan = await planOf();
      assert.equal(plan.tiles.length, 9);
      assert.deepEqual(await drawn(), plan.tiles.map((t) => [t.x, t.y, t.width, t.height]));
      assert.match(await page.locator(".combine-note").textContent(), /333–334 × 213–214 px/);
      // Tile-size mode: edge tiles keep the leftover pixels.
      await page.locator(".segmented label", { hasText: "Tile size" }).click();
      await page.getByRole("spinbutton", { name: "Tile width (px)", exact: true }).fill("400");
      await page.getByRole("spinbutton", { name: "Tile height (px)", exact: true }).fill("400");
      // The first tile height already gave six tiles, so the count alone doesn't say the typed one has arrived.
      await page.waitForFunction(async () => { const call = window.__calls.filter((c) => c[0] === "split_layout").at(-1); return (await window.__plan(call[1].id, call[1].options)).tiles?.[0]?.height === 400; });
      await page.getByRole("button", { name: "Split into 6 tiles", exact: true }).waitFor();
      assert.deepEqual((await planOf()).tiles.at(-1), { row: 1, column: 2, x: 800, y: 400, width: 201, height: 240 });
      // An impossible request explains itself and cannot run.
      await page.getByRole("spinbutton", { name: "Tile width (px)", exact: true }).fill("1");
      await page.getByRole("spinbutton", { name: "Tile height (px)", exact: true }).fill("1");
      await page.locator(".combine-placeholder [role=alert]").waitFor();
      assert.match(await page.locator(".combine-placeholder").textContent(), /10000 files/);
      assert.equal(await page.locator(".tool-action-bar button.primary").isDisabled(), true);
      await page.locator(".segmented label", { hasText: "Grid" }).click();
      await page.getByRole("button", { name: "Split into 9 tiles", exact: true }).waitFor();
      // Lossy formats reveal quality and the colour behind transparency.
      await page.locator(".segmented label", { hasText: "JPEG" }).click();
      await page.getByRole("slider", { name: "Quality" }).waitFor();
      // The slider pairs its track with an exact number box and a reset.
      {
        const track = page.getByRole("slider", { name: "Quality" });
        const box = page.getByLabel("Quality, exact value");
        assert.equal(await track.inputValue(), "90");
        assert.equal(await box.inputValue(), "90");
        assert.equal(await page.getByRole("button", { name: /Reset Quality/ }).isVisible(), false, "no reset shown at the default");
        await box.fill("55");
        assert.equal(await track.inputValue(), "55", "typing an exact value moves the track");
        await track.focus();
        await page.keyboard.press("ArrowRight");
        assert.equal(await box.inputValue(), "56", "the arrow keys move the number too");
        await box.fill("250");
        await page.getByText("Use 1 to 100").waitFor();
        assert.equal(await track.inputValue(), "56", "an out-of-range number is not applied while typing");
        await box.blur();
        assert.equal(await box.inputValue(), "100", "leaving the box clamps it into range");
        assert.equal(await track.inputValue(), "100");
        await page.getByRole("button", { name: "Reset Quality to 90 %" }).click();
        assert.equal(await box.inputValue(), "90", "reset returns the default");
        const rect = await track.boundingBox();
        await page.mouse.move(0, 0);
        const scrolledBefore = await page.evaluate(() => [scrollY, ...[...document.querySelectorAll("*")].filter((e) => e.scrollTop).map((e) => e.scrollTop)].join());
        await page.mouse.move(rect.x + rect.width * 0.2, rect.y + rect.height / 2);
        await page.mouse.down();
        await page.mouse.move(rect.x + rect.width * 0.8, rect.y + rect.height / 2 + 30, { steps: 8 });
        assert.equal(await page.evaluate(() => String(getSelection())), "", "dragging the track selects no text");
        await page.mouse.up();
        const dragged = Number(await box.inputValue());
        assert.ok(dragged > 65 && dragged < 95, `the track follows the pointer (${dragged})`);
        assert.equal(await page.evaluate(() => [scrollY, ...[...document.querySelectorAll("*")].filter((e) => e.scrollTop).map((e) => e.scrollTop)].join()), scrolledBefore, "dragging does not scroll anything");
      }
      await page.getByLabel("Colour behind transparent areas", { exact: true }).waitFor();
      // Another selected image can be split instead.
      await closeSettings();
      await page.getByRole("combobox", { name: "Image to split" }).click();
      await page.getByRole("option", { name: "logo.png" }).click();
      await page.waitForFunction(() => window.__calls.filter((c) => c[0] === "split_layout").at(-1)[1].id === "b");
      await page.getByRole("combobox", { name: "Image to split" }).click();
      await page.getByRole("option", { name: "poster.png" }).click();
      await openSettings();
      // Advanced stays collapsed until asked for.
      assert.equal(await page.locator("details.edit-disclosure").evaluate((d) => d.open), false);
      await page.locator("details.edit-disclosure summary").click();
      await page.getByLabel("Folder name").waitFor();
      assert.equal(await page.getByLabel("Folder name").getAttribute("placeholder"), "poster-tiles");
      const audit = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
      assert.deepEqual(audit.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(" | ")}`), []);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
      if (process.env.FILEWIRL_CAPTURE_DIR) {
        await mkdir(process.env.FILEWIRL_CAPTURE_DIR, { recursive: true });
        await page.screenshot({ path: join(process.env.FILEWIRL_CAPTURE_DIR, `split-${width}-${theme}.png`) });
      }
      // Export, History and cancellation.
      await closeSettings();
      await page.getByRole("button", { name: "Split into 9 tiles", exact: true }).click();
      // The result comes into view by itself, also where the settings are a drawer.
      await page.locator(".combine-saved").waitFor();
      const saved = await page.evaluate(() => window.__saves.at(-1));
      assert.equal(saved.id, "a");
      assert.deepEqual([saved.options.mode, saved.options.columns, saved.options.rows, saved.options.format], ["grid", 3, 3, "jpeg"]);
      await page.waitForFunction(() => window.__history?.length);
      const record = await page.evaluate(() => window.__history.at(-1));
      assert.equal(record.operation, "split");
      assert.equal(record.outputs[0].id, "out");
      await page.evaluate(() => (window.__hold = true));
      await page.locator(".segmented label", { hasText: "PNG" }).click();
      await page.waitForFunction(() => !document.querySelector(".tool-action-bar button.primary").disabled);
      await closeSettings();
      await page.getByRole("button", { name: "Split into 9 tiles", exact: true }).click();
      await page.getByRole("button", { name: "Cancel", exact: true }).click();
      // Cancelling is a choice: it is said plainly, and nothing calls it a failure.
      await page.getByText("Stopped. Nothing was saved.").first().waitFor();
      assert.equal(await page.getByRole("alert").filter({ hasText: /cancel/i }).count(), 0);
      await soon(() => page.evaluate(() => window.__cancelled), true);
      assert.deepEqual(JSON.parse(await page.evaluate(() => localStorage.getItem("filewirl-split-settings"))).columns, 3);
      assert.deepEqual(errors, []);
      await context.close();
    }
  console.log("Split image workspace contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
