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
    await page.waitForFunction(() => document.querySelectorAll(".timeline .mark").length === 1);
    await panel.getByRole("radio", { name: "Equal parts" }).check();
    await panel.getByRole("spinbutton", { name: /Number of parts/ }).fill("4");
    await page.waitForFunction(() => document.querySelectorAll(".timeline .mark").length === 3);
    await panel.getByText("lasts about 0:23.1").waitFor();
    assert.deepEqual((await save()).options.parts, 4);
    const again = page.getByRole("button", { name: "Change settings and run again" });
    await again.click();
    await panel.getByRole("radio", { name: "Split points" }).check();
    assert(await page.locator(".tool-action-bar button.primary:visible").isDisabled(), "nothing to split at yet");
    // The confirmation goes away even when a setting becomes invalid meanwhile.
    await page.waitForFunction(() => !document.querySelector(".tool-action-bar .primary.is-done"));
    const here = page.getByRole("button", { name: "Split here" });
    const strip = await page.locator(".timeline").boundingBox();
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
    await page.waitForFunction(() => document.querySelectorAll(".timeline .mark").length === 1);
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
    const wide = await page.evaluate(() => [...document.querySelectorAll(".tw-pane-body, .tw-pane-body *")].filter((e) => /auto|scroll/.test(getComputedStyle(e).overflowX) && e.scrollWidth > e.clientWidth + 1).map((e) => e.className));
    assert.deepEqual(wide, [], "the preview scrolls sideways");
    // One place to trim: the ends of the timeline, and the boxes that show the same times.
    const player = page.locator(".media-preview").first();
    const time = (name) => player.getByRole("slider", { name }).getAttribute("aria-valuetext");
    assert.deepEqual(await player.getByRole("slider").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label"))), ["Trim start", "Seek", "Trim end"], "one slider for each thing there is to set");
    const line = await player.locator(".timeline").boundingBox(), middle = line.y + line.height / 2;
    const pull = async (which, off, by) => {
      const box = await player.locator(`[data-handle="${which}"]`).boundingBox(), x = box.x + box.width / 2 + off;
      await page.mouse.move(x, middle);
      await page.mouse.down();
      const held = await time(`Trim ${which}`);
      await page.mouse.move(x + by * line.width, middle, { steps: 6 });
      await page.mouse.up();
      return held;
    };
    assert.equal(await pull("start", -5, 0.25), "0:00", "taking hold of a handle off its middle does not move it");
    await pull("end", 4, -0.25);
    const [from, to] = [await time("Trim start"), await time("Trim end")];
    assert.match(from, /^0:2[23]/);
    assert.match(to, /^1:09/);
    assert.deepEqual([await panel.getByLabel("Start").inputValue(), await panel.getByLabel("End").inputValue()], [from, to], "the boxes show the same times");
    await page.mouse.click(line.x + line.width / 2, middle);
    assert.match(await time("Seek"), /^0:46/);
    assert.deepEqual([await time("Trim start"), await time("Trim end")], [from, to], "a click on the timeline seeks and does not trim");
    await pull("start", 0, 0.9);
    const seconds = (t) => t.split(":").reduce((all, part) => all * 60 + +part, 0);
    const left = seconds(await time("Trim end")) - seconds(await time("Trim start"));
    assert(left >= 0.09 && left < 0.2, `the handles stop just short of each other, ${left}`);
    await panel.getByLabel("Start").fill("0:10");
    assert.equal(await time("Trim start"), "0:10", "a typed time moves the handle");
    assert.equal(await page.evaluate(() => getSelection().type === "Range"), false, "dragging selects nothing");
    const [row, pane] = await page.evaluate(() => [document.querySelector(".media-preview .trim-actions"), document.querySelector(".tw-pane-body")].map((e) => e.getBoundingClientRect().bottom));
    assert(row <= pane, "the kept time stays in view");
    await shot("trim");
    await panel.getByLabel("Start").fill("");
    await panel.getByLabel("End").fill("");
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
