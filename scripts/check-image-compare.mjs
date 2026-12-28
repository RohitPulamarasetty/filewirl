// Comparing a picture with its edit or saved copy: the divider, side by side,
// zoom counted in the picture's own pixels, and the actual pixels when zoomed in.
//   FILEWIRL_SHOTS=/tmp/compare node scripts/check-image-compare.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import { extname, join, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { still } from "./ui-wait.mjs";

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
    await page.addInitScript(() => {
      const native = window.__TAURI_INTERNALS__, real = native.invoke;
      window.__details = [];
      native.invoke = async (command, args, ...rest) => {
        if (command === "preview_edits") return { ...(await real(command, args, ...rest)), detail_id: "trial", ...window.__trial };
        if (command !== "preview_detail") return real(command, args, ...rest);
        window.__details.push(args);
        if (window.__failDetail) throw "This image token expired.";
        const c = document.createElement("canvas");
        c.width = args.width; c.height = args.height;
        const g = c.getContext("2d");
        for (let x = 0; x < c.width; x += 8) for (let y = 0; y < c.height; y += 8) {
          g.fillStyle = `rgb(${((args.from.x + x) >> 3) & 1 ? 230 : 30} ${args.id === "trial" ? 160 : 60} ${((args.from.y + y) >> 3) & 1 ? 230 : 30})`;
          g.fillRect(x, y, 8, 8);
        }
        return c.toDataURL();
      };
    });
    const shot = async (name) => {
      if (shots) await page.screenshot({ path: join(shots, `${name}-${theme}.png`) });
      const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
      assert.deepEqual(found.map((v) => `${name} ${v.id} ${v.nodes.map((n) => n.target).join(" ")}`), []);
    };
    const button = (name) => page.getByRole("button", { name, exact: true }).locator("visible=true");
    const zoom = async (value) => {
      const box = page.getByRole("spinbutton", { name: "Zoom percentage", exact: true });
      await box.fill(String(value));
      await box.press("Tab");
    };
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await page.evaluate(() => (window.__tool = "adjust"));
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Adjust colours");
    await page.keyboard.press("Enter");
    await page.locator("main button.choose:visible").filter({ hasText: /^Choose/ }).first().click();
    await page.locator(".tool-action-bar:visible").first().waitFor();
    const look = async (name) => {
      const before = await page.evaluate(() => window.__native.previews?.length ?? 0);
      await button(name).click();
      await page.waitForFunction((n) => (window.__native.previews?.length ?? 0) > n, before);
      await page.getByText("Preview only. Nothing saved.").waitFor();
    };
    await look("Dramatic");
    await button("Compare").click();

    // Sizes and the saving stand beside both ways to compare.
    const saving = await page.locator(".comparison figcaption").last().innerText();
    assert.match(saving, /1600 × 1067/);
    assert.match(saving, /% (smaller|larger)|the same size/);
    const bars = await page.evaluate(() => [".view-bar", ".image-stage"].map((s) => { const b = document.querySelector(s).getBoundingClientRect(); return [b.top, b.bottom]; }));
    assert.ok(bars[0][1] <= bars[1][0], `no button covers the picture: ${JSON.stringify(bars)}`);
    // Dragging across the pair, from the gap between them, selects nothing.
    const pair = await page.locator(".comparison").boundingBox();
    await page.mouse.move(pair.x + pair.width / 2, pair.y + pair.height * 0.6);
    await page.mouse.down();
    await page.mouse.move(pair.x + pair.width * 0.3, pair.y + pair.height * 0.6, { steps: 4 });
    await page.mouse.up();
    assert.notEqual(await page.evaluate(() => getSelection().type), "Range", "a drag selects nothing");
    await shot("side-by-side");
    await button("Divider").click();
    await page.getByText(/Original on the left, edit preview on the right/).waitFor();
    const clip = () => page.locator(".wipe-overlay").evaluate((el) => getComputedStyle(el).clipPath);
    const reveal = page.getByRole("slider", { name: "Divider", exact: true });
    const original = async () => Number(await reveal.getAttribute("aria-valuenow"));
    await reveal.focus();
    await page.keyboard.press("End");
    assert.equal(await original(), 100, "End shows only the original");
    await page.keyboard.press("PageDown"); await page.keyboard.press("PageDown");
    for (let i = 0; i < 5; i++) await page.keyboard.press("ArrowLeft");
    assert.equal(await clip(), "inset(0px 0px 0px 75%)", "the edit is on the right, where the text says");
    const area = await page.locator(".wipe-overlay").boundingBox();
    const line = await page.locator(".wipe-line").boundingBox();
    assert.ok(Math.abs(line.x + line.width / 2 - (area.x + area.width * 0.75)) < 2, "the line stands on the edge");
    // The line itself can be dragged, to the ends and no further.
    await page.mouse.move(line.x + 1, line.y + line.height / 3);
    await page.mouse.down();
    await page.mouse.move(area.x + area.width * 0.4, line.y + line.height / 3, { steps: 4 });
    assert.equal(await original(), 40);
    await shot("divider");
    await page.mouse.move(area.x + area.width + 300, line.y + 40);
    assert.equal(await original(), 100);
    await page.mouse.move(area.x + area.width / 2, line.y + 40);
    await page.mouse.up();
    assert.equal(await original(), 50);

    // 100% is one pixel of the picture, not of its 800-pixel preview.
    await zoom(100);
    await page.waitForFunction(() => Math.abs(document.querySelector(".wipe-overlay").getBoundingClientRect().width - 1600) < 1);
    await zoom(400);
    const tiles = () => page.locator(".preview-canvas img.detail");
    await page.waitForFunction(() => document.querySelectorAll(".preview-canvas img.detail").length === 2);
    /** Every part must lie exactly over the pixels it was made from. */
    const placed = () => page.evaluate(() => {
      const whole = document.querySelector(".wipe-overlay").getBoundingClientRect();
      return ["a", "trial"].map((id, i) => {
        const asked = window.__details.filter((d) => d.id === id).at(-1), box = document.querySelectorAll(".preview-canvas img.detail")[i].getBoundingClientRect(), by = whole.width / 1600;
        return [box.left - whole.left - asked.from.x * by, box.top - whole.top - asked.from.y * by, box.width - asked.width * by].map((v) => Math.round(Math.abs(v)));
      });
    });
    assert.deepEqual((await placed()).flat().filter((v) => v > 1), []);
    const seen = await page.evaluate(() => { const v = document.querySelector(".preview-viewport"), d = window.__details.at(-1); return d.width * 4 >= Math.min(v.clientWidth, 6400) - 4 && d.height * 4 >= Math.min(v.clientHeight, 4268) - 4; });
    assert.ok(seen, "the part covers what is in view");
    await shot("actual-pixels");
    const asked = await page.evaluate(() => window.__details.length);
    await page.locator(".preview-viewport").evaluate((el) => el.scrollBy(500, 300));
    await page.waitForFunction((n) => window.__details.length >= n + 2, asked);
    assert.deepEqual((await still(placed)).flat().filter((v) => v > 1), [], "and follows the view");
    assert.ok((await page.evaluate(() => window.__details.length)) <= asked + 4, "scrolling asks once it rests");

    // Side by side at the same zoom, both show their actual pixels.
    await button("Side by side").click();
    await page.waitForFunction(() => document.querySelectorAll(".comparison img.detail").length === 2);
    // Back at the fitted size the preview is enough.
    await button("Fit").click();
    await page.waitForFunction(() => !document.querySelector("img.detail"));

    // A copy of half the size still lies over the original.
    await page.evaluate(() => (window.__trial = { width: 800, height: 534 }));
    await look("Vivid");
    await button("Compare").click();
    if (await button("Divider").count()) await button("Divider").click();
    await page.getByText(/800 × 534/).first().waitFor();
    await zoom(200);
    const boxes = await page.locator(".preview-canvas > img:not(.detail)").evaluateAll((all) => all.map((el) => Math.round(el.getBoundingClientRect().width)));
    assert.deepEqual(boxes, [3200, 3200]);
    // Without actual pixels the preview stays, and nothing breaks.
    await page.evaluate(() => (window.__failDetail = true));
    await zoom(500);
    await page.waitForFunction(() => !document.querySelector("img.detail"));
    assert.equal(await page.locator(".preview-canvas > img:not(.detail)").count(), 2);
    assert.deepEqual(errors, []);
    await page.context().close();
  }));
  console.log("✓ Image comparison: divider, side by side, true zoom, actual pixels in place, different sizes; both themes, axe clean");
} finally {
  await browser.close();
  server.close();
}
