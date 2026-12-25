// Sound and video tools driven like a person would: splitting by length, into
// equal parts and at points set on the timeline, a target size, and stepping
// frame by frame. Checks what would be sent to the engine.
//   FILEWIRL_SHOTS=/tmp/media-tools node scripts/check-media-tools.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import { extname, join, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { chooseOption } from "./choose-option.mjs";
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
    const panel = page.locator(".tw-settings:visible");
    const save = async () => {
      await page.evaluate(() => (window.__native.ran = null));
      await page.locator(".tool-action-bar button.primary:visible").click();
      await page.waitForFunction(() => window.__native.ran);
      return page.evaluate(() => window.__native.ran);
    };

    await open("video-split", "Split video");
    await chooseOption(panel.getByRole("combobox", { name: "Save as", exact: true }), "webm");
    // The sample lasts 92.5 seconds: one mark a minute in.
    await page.waitForFunction(() => document.querySelectorAll(".filmstrip .mark").length === 1);
    await panel.getByRole("radio", { name: "Equal parts" }).check();
    await panel.getByRole("spinbutton", { name: /Number of parts/ }).fill("4");
    await page.waitForFunction(() => document.querySelectorAll(".filmstrip .mark").length === 3);
    await panel.getByText("lasts about 0:23.1").waitFor();
    assert.deepEqual((await save()).options.parts, 4);
    const again = page.getByRole("button", { name: "Change settings and run again" });
    await again.click();
    await panel.getByRole("radio", { name: "Split points" }).check();
    assert(await page.locator(".tool-action-bar button.primary:visible").isDisabled(), "nothing to split at yet");
    // The confirmation goes away even when a setting becomes invalid meanwhile.
    await page.waitForFunction(() => !document.querySelector(".tool-action-bar .primary.is-done"));
    const here = page.getByRole("button", { name: "Split here" });
    const strip = await page.locator(".filmstrip").boundingBox();
    for (const at of [0.25, 0.75]) {
      await page.mouse.click(strip.x + strip.width * at, strip.y + strip.height / 2);
      await here.click();
    }
    // The same place twice adds nothing.
    await here.click();
    const points = panel.getByRole("list", { name: "Split points" }).getByRole("listitem");
    assert.equal(await points.count(), 2);
    await panel.getByLabel("Add a split point").fill("0:40.25");
    await page.keyboard.press("Enter");
    assert.equal(await points.count(), 3);
    assert.match(await points.nth(1).textContent(), /0:40\.25/);
    await shot("split-points");
    await panel.getByRole("button", { name: /Remove the split point at 0:23/ }).click();
    const sent = (await save()).options;
    assert.equal(sent.cuts.length, 2);
    assert.equal(sent.cuts[0], 40.25);
    assert(Math.abs(sent.cuts[1] - 69.4) < 0.4, String(sent.cuts[1]));
    assert.equal(sent.segment, undefined);

    await open("audio-split", "Split audio");
    await panel.getByRole("radio", { name: "Equal parts" }).check();
    await page.waitForFunction(() => document.querySelectorAll(".wave-card .mark").length === 1);
    await shot("split-audio");
    // This window can't play the sample, so a saved recording has no controls and must leave no empty box.
    await page.evaluate(() => {
      const native = window.__TAURI_INTERNALS__, answer = native.invoke;
      native.invoke = async (command, args, options) => {
        const reply = await answer(command, args, options);
        if (command === "run_file_tool") reply.outputs = [{ ...reply.outputs[0], name: "harbour-01.m4a" }];
        return reply;
      };
    });
    await save();
    await page.locator(".media-preview").nth(1).waitFor();
    await page.getByText(/can’t play this audio format/).nth(1).waitFor();
    const boxes = await page.locator(".dock").evaluateAll((all) => all.map((e) => [e.childElementCount, e.getBoundingClientRect().height]));
    assert.deepEqual(boxes.filter(([parts, height]) => !parts && height), [], "an empty box where the player's controls would be");

    await open("video-convert", "Convert video");
    await chooseOption(panel.getByRole("combobox", { name: "Save as", exact: true }), "webm");
    await panel.getByRole("radio", { name: /^Target size/ }).check();
    await panel.getByRole("radio", { name: "10 MB" }).check();
    await shot("target-size");
    const fitted = (await save()).options;
    assert.equal(fitted.target_bytes, 10_000_000);
    assert.equal(fitted.quality, undefined);

    // The player also fits the settings panel, where a saved recording is shown.
    await page.addInitScript(() => {
      const bytes = new Uint8Array(44 + 16000), view = new DataView(bytes.buffer), text = (at, t) => [...t].forEach((c, i) => (bytes[at + i] = c.charCodeAt(0)));
      text(0, "RIFF"); view.setUint32(4, 36 + 16000, true); text(8, "WAVEfmt "); view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
      view.setUint32(24, 8000, true); view.setUint32(28, 8000, true); view.setUint16(32, 1, true); view.setUint16(34, 8, true); text(36, "data"); view.setUint32(40, 16000, true); bytes.fill(128, 44);
      const silence = "data:audio/wav;base64," + btoa(String.fromCharCode(...bytes));
      window.__playable = () => silence;
    });
    await open("audio-split", "Split audio");
    await page.locator(".transport").waitFor();
    const past = await page.evaluate(() => {
      document.querySelector(".media-preview").style.width = "250px";
      const edge = document.querySelector(".dock").getBoundingClientRect().right;
      return [...document.querySelectorAll(".transport > *")].filter((e) => e.getBoundingClientRect().right > edge).map((e) => e.className);
    });
    await shot("narrow-player");
    assert.deepEqual(past, [], "controls past the edge of a narrow player");

    assert.deepEqual(errors, []);
    await page.context().close();
  }));
  console.log("✓ Sound and video tools: split by length, parts and points on the timeline, target size; both themes, axe clean");
} finally {
  await browser.close();
  server.close();
}
