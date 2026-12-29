// Image editing driven like a person would: looks, light and colour sliders,
// straightening, turned and repeated watermarks, and the preview that refreshes
// by itself. Checks what would be sent to the engine.
//   FILEWIRL_SHOTS=/tmp/image-edits node scripts/check-image-edits.mjs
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
    // Previews can be made to fail, from the moment the page loads or later.
    await page.addInitScript(() => {
      window.__failPreviews = sessionStorage.getItem("fail-previews") === "yes";
      const native = window.__TAURI_INTERNALS__, real = native.invoke;
      native.invoke = (command, ...rest) => {
        if (command !== "preview_edits" || !window.__failPreviews) return real(command, ...rest);
        window.__failedAngle = rest[0].options.straighten;
        return Promise.reject("The picture could not be read.");
      };
    });
    const open = async (id, title, ready = ".tool-action-bar:visible") => {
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
    const settings = page.locator(".tw-settings:visible");
    const slider = (name) => settings.getByRole("slider", { name, exact: true });
    const set = async (name, value) => { await slider(name).fill(String(value)); };
    const previews = () => page.evaluate(() => (window.__native.previews ?? []).length);
    /** Waits for the preview that follows a change and returns what it asked for. */
    const refreshed = async (before) => {
      await page.waitForFunction((n) => (window.__native.previews ?? []).length > n, before);
      const { options } = await page.evaluate(() => window.__native.previews.at(-1));
      await page.getByText("Preview only. Nothing saved.").waitFor();
      return options;
    };

    await open("adjust", "Adjust colours");
    await page.waitForTimeout(500);
    assert.equal(await previews(), 0, "nothing to preview before a change");
    const looks = settings.getByRole("group", { name: "Looks" });
    assert.equal(await looks.getByRole("button", { name: "Original" }).getAttribute("aria-pressed"), "true");
    await looks.getByRole("button", { name: "Dramatic" }).click();
    let sent = (await refreshed(0)).adjustments;
    assert.deepEqual([sent.contrast, sent.highlights, sent.shadows, sent.vibrance], [28, -35, 20, 15]);
    await shot("look");
    // A burst of changes ends in one preview of the last state.
    let count = await previews();
    // Sent from inside the page: a busy computer must not stretch the burst.
    await settings.getByRole("slider", { name: "Temperature" }).evaluate((slider) => {
      for (const value of [10, 20, 30, 40]) {
        slider.value = value;
        slider.dispatchEvent(new Event("input", { bubbles: true }));
      }
    });
    sent = (await refreshed(count)).adjustments;
    assert.equal(sent.temperature, 40);
    assert.equal(await previews(), count + 1);
    // Saving a look, using it and deleting it.
    await settings.getByRole("button", { name: "Save these settings as a look" }).click();
    await settings.getByRole("textbox", { name: "Name of the look" }).fill("vivid");
    await settings.getByRole("button", { name: "Save", exact: true }).click();
    await settings.getByText("That name is taken.").waitFor();
    await settings.getByRole("textbox", { name: "Name of the look" }).fill("Product photos");
    await settings.getByRole("button", { name: "Save", exact: true }).click();
    await looks.getByRole("button", { name: "Original" }).click();
    await page.waitForFunction(() => !document.querySelector(".edit-preview-note"));
    assert.equal(await slider("Temperature").inputValue(), "0");
    await page.reload();
    await open("adjust", "Adjust colours");
    await looks.getByRole("button", { name: "Product photos", exact: true }).click();
    assert.equal(await slider("Temperature").inputValue(), "40");
    assert.equal(await slider("Contrast").inputValue(), "28");
    await shot("look-saved");
    await looks.getByRole("button", { name: "Delete the look Product photos" }).click();
    assert.equal(await looks.getByRole("button", { name: "Product photos", exact: true }).count(), 0);
    // Saving shows the saved copy, not another preview of it.
    await page.getByText("Preview only. Nothing saved.").waitFor();
    count = await previews();
    await page.locator(".tool-action-bar button.primary:visible").click();
    await page.getByText("New copy saved").waitFor();
    await page.waitForTimeout(600);
    assert.equal(await previews(), count);

    await open("rotate", "Rotate and flip");
    await set("Straighten", 3.5);
    await page.waitForFunction(() => window.__native.previews?.at(-1)?.options.straighten === 35);
    await page.getByText("Preview only. Nothing saved.").waitFor();
    await shot("straighten");

    await open("watermark", "Watermark images");
    await settings.getByRole("textbox", { name: "Watermark text" }).fill("© Alex Morgan");
    await set("Text angle", 30);
    await settings.getByRole("switch", { name: "Repeat text over the picture" }).check();
    assert.equal(await settings.getByRole("group", { name: "Text position" }).count(), 0, "a repeated mark has no position");
    await set("Text spacing", 120);
    await page.waitForFunction(() => window.__native.previews?.at(-1)?.options.text_watermark?.layout.repeat_gap === 120);
    sent = await page.evaluate(() => window.__native.previews.at(-1).options);
    assert.deepEqual(sent.text_watermark.layout, { angle: 30, repeat_gap: 120 });
    await page.getByText("Preview only. Nothing saved.").waitFor();
    await shot("watermark");

    // A preview that fails says why and brings back the button to try again. The tool makes a
    // first preview by itself; the button is named for whether one is already shown.
    for (const [shown, name] of [[false, "Preview selected image"], [true, "Update edit preview"]]) {
      await page.evaluate((fail) => sessionStorage.setItem("fail-previews", fail), shown ? "" : "yes");
      await open("rotate", "Rotate and flip");
      if (shown) await page.getByText("Preview only. Nothing saved.").waitFor();
      await page.evaluate(() => (window.__failPreviews = true));
      const again = page.locator(".tool-action-bar:visible").getByRole("button", { name });
      if (shown) assert.equal(await again.count(), 0, "previews refresh by themselves until one fails");
      await set("Straighten", 2);
      // The button may be there from the first preview; the change makes one more, and that has to fail too.
      await page.waitForFunction(() => window.__failedAngle === 20);
      await again.waitFor();
      await page.evaluate(() => (window.__failPreviews = false));
      await again.click();
      await page.getByText("Preview only. Nothing saved.").waitFor();
      await again.waitFor({ state: "detached" });
    }

    assert.deepEqual(errors, []);
    await page.context().close();
  }));
  console.log("✓ Image edits: looks, sliders, straightening, repeated watermarks and the self-refreshing preview; both themes, axe clean");
} finally {
  await browser.close();
  server.close();
}
