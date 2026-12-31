// Every slider in every tool, handled as a person would: a click on its track, a
// drag, the arrow keys, Home and End, the number beside it and its reset. Other
// checks set a slider's value from code, which also passes when its track is dead.
// The settings that reveal more sliders (tabs, switches, sections) are opened too.
//
//   node scripts/check-sliders.mjs
//   FILEWIRL_ONLY=adjust,video-convert FILEWIRL_TEST_BROWSER=chromium node scripts/check-sliders.mjs
//   FILEWIRL_PART=1/3 runs a third of the tools. FILEWIRL_LIST=1 names each slider.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { still, within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const [part, parts] = (process.env.FILEWIRL_PART ?? "1/1").split("/").map(Number);
const only = process.env.FILEWIRL_ONLY?.split(",");
const tools = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"))
  .filter((t) => !only || only.includes(t.id)).filter((_, i) => i % parts === part - 1);
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };

/** Twenty seconds of quiet sound, and a short real video. */
const wav = Buffer.alloc(44 + 160_000, 128);
wav.write("RIFF", 0); wav.writeUInt32LE(36 + 160_000, 4); wav.write("WAVEfmt ", 8); wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22);
wav.writeUInt32LE(8000, 24); wav.writeUInt32LE(8000, 28); wav.writeUInt16LE(1, 32); wav.writeUInt16LE(8, 34); wav.write("data", 36); wav.writeUInt32LE(160_000, 40);
const media = { "/__sound.wav": ["audio/wav", wav], "/__video.mp4": ["video/mp4", await readFile(resolve(root, "crates/core/tests/fixtures/codecs/h264-aac.mp4"))] };

const server = createServer(async (req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  if (media[path]) {
    const [type, body] = media[path], range = /bytes=(\d*)-(\d*)/.exec(req.headers.range ?? "");
    const from = Number(range?.[1] || 0), to = range?.[2] ? Math.min(Number(range[2]), body.length - 1) : body.length - 1;
    res.writeHead(range ? 206 : 200, { "content-type": type, "accept-ranges": "bytes", "content-length": to - from + 1, ...(range && { "content-range": `bytes ${from}-${to}/${body.length}` }) });
    return res.end(body.subarray(from, to + 1));
  }
  const file = resolve(web, "." + path.replace(/^\/$/, "/index.html"));
  const body = file.startsWith(web + sep) && types[extname(file)] ? await readFile(file).catch(() => null) : null;
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(file)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "chromium" ? chromium : webkit).launch();
const problems = [], seen = [];

/** What a slider says about itself. The playhead and the trim handles share the
 *  timeline as their track; only the playhead answers a click on it. */
const read = (el) => {
  const line = el.closest(".timeline"), held = el.closest("[data-handle]");
  const box = (line ?? el).getBoundingClientRect(), style = getComputedStyle(el);
  const number = el.closest(".slider-row, .preset-exact, .preview-zoom")?.querySelector('input[type="number"]');
  return { value: el.valueAsNumber, min: Number(el.min || 0), max: Number(el.max || 100), step: Number(el.step) || 1, x: box.x, y: box.y, w: box.width, h: box.height,
    text: el.getAttribute("aria-valuetext"), number: number && number.value, pair: !!held && held.dataset.handle !== "head",
    thumb: held ? 0 : 16, grip: held && held.dataset.handle !== "head" ? held.getBoundingClientRect().x + held.getBoundingClientRect().width / 2 - box.x : null, rtl: style.direction === "rtl" };
};

async function tryOne(page, slider, name, where) {
  const bad = (what) => problems.push(`${where}: "${name}" ${what}`);
  await slider.scrollIntoViewIfNeeded();
  const now = () => slider.evaluate(read);
  const first = await now();
  if (!(first.max > first.min)) return bad("has no range");
  if (first.h < 24) bad(`is ${Math.round(first.h)} px tall, too small to take hold of (24 needed)`);
  if (first.w < 60) bad(`is only ${Math.round(first.w)} px wide`);
  const { thumb } = first, span = first.max - first.min;
  const at = (part, b) => [b.x + thumb / 2 + part * (b.w - thumb), b.y + b.h / 2];
  const partOf = (b) => (b.value - b.min) / (b.max - b.min);
  const near = (b, part) => Math.abs(partOf(b) - part) <= Math.max(0.05, (1.01 * b.step) / span, 3 / b.w);
  // Trim handles are dragged, each on its own side; a click on the track is the playhead's.
  const places = first.pair ? (/end$/i.test(name) ? [0.8, 0.65] : [0.2, 0.35]) : [0.25, 0.7];
  for (const part of places) {
    const b = await now();
    // A press on the handle itself holds it, and rightly moves nothing.
    if (Math.abs(partOf(b) - part) * (b.w - thumb) < thumb) continue;
    await page.mouse.click(...at(part, b));
    if (first.pair) await page.waitForTimeout(60);
    else await within(2000, async () => near(await now(), part));
    const after = await now();
    if (first.pair) { if (after.value !== b.value) bad("moves when the timeline is clicked"); continue; }
    if (!near(after, part)) { bad(`ignores a click on its track (asked for ${Math.round(part * 100)}%, shows ${Math.round(partOf(after) * 100)}%)`); break; }
  }
  // Taken by the handle and pulled along in small steps.
  // From where it rests: a panel that is still taking its place would leave the pull beside the mark.
  const from = await still(now, 200), goal = first.pair ? places[0] : 0.5;
  const off = from.grip === null ? 0 : from.x + from.grip - at(partOf(from), from)[0];
  const pull = (part) => { const [x, y] = at(part, from); return [x + off, y]; };
  await page.mouse.move(...pull(partOf(from)));
  await page.mouse.down();
  for (let n = 1; n <= 8; n++) await page.mouse.move(...pull(partOf(from) + ((goal - partOf(from)) * n) / 8));
  await page.mouse.up();
  await within(2000, async () => near(await now(), goal));
  const dragged = await now();
  if (!near(dragged, goal)) bad(`does not follow a drag (asked for ${Math.round(goal * 100)}%, shows ${Math.round(partOf(dragged) * 100)}%)`);
  if (dragged.number !== null && dragged.number !== undefined && Math.abs(Number(dragged.number) - dragged.value) > dragged.step / 2) bad(`shows ${dragged.value} and the box beside it ${dragged.number}`);
  // Keys, from the middle so both directions have room.
  await slider.focus();
  const press = async (key) => { const b = await now(); await page.keyboard.press(key); await within(2000, async () => (await now()).value !== b.value); return [b, await now()]; };
  let [a, b] = await press("ArrowRight");
  if (!(b.value > a.value)) bad("does not move with the right arrow");
  [a, b] = await press("ArrowLeft");
  if (!(b.value < a.value)) bad("does not move with the left arrow");
  if (!first.pair) {
    [, b] = await press("Home");
    if (Math.abs(b.value - b.min) > b.step) bad(`does not reach its lowest value with Home (${b.value} of ${b.min})`);
    const low = b.text;
    [, b] = await press("End");
    if (Math.abs(b.value - b.max) > b.step * 1.01 && partOf(b) < 0.98) bad(`does not reach its highest value with End (${b.value} of ${b.max})`);
    if (low !== null && low === b.text) bad(`says "${low}" at both ends`);
  }
  // A reset, where there is one, brings back what it names.
  const reset = slider.locator("xpath=ancestor::*[contains(@class,'slider-row')]").locator(".slider-reset");
  if (await reset.count()) {
    await reset.click();
    const wanted = Number(/to (-?[\d.]+)/.exec(await reset.getAttribute("aria-label"))?.[1]);
    if ((await now()).value !== wanted) bad(`resets to ${(await now()).value}, not ${wanted}`);
  }
}

try {
  // Several tools at once, each worker in a window of its own.
  const waiting = [...tools];
  await Promise.all(Array.from({ length: Number(process.env.FILEWIRL_WORKERS ?? 4) }, async () => {
  const context = await browser.newContext({ viewport: { width: 1280, height: 860 }, reducedMotion: "reduce", locale: "en-US" });
  await context.addInitScript(toolDoubles);
  await context.addInitScript(() => { window.__playable = () => (/audio/.test(window.__tool ?? "") && !/video/.test(window.__tool) ? "/__sound.wav" : "/__video.mp4"); });
  const page = await context.newPage();
  page.setDefaultTimeout(5000);
  page.on("pageerror", (e) => problems.push(`script error: ${e.message}`));
  for (let tool; (tool = waiting.shift()); ) {
    try {
      await page.goto(base);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate((id) => (window.__tool = id), tool.id);
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { level: 1, name: tool.title }).waitFor();
      if (tool.id === "qr-create") await page.getByLabel("Text or link").fill("https://example.com");
      if (tool.id === "barcode-create") await page.getByLabel("Text or number").fill("4006381333931");
      await page.locator("main :is(button.choose, button.text-link):visible").filter({ hasText: /^(Choose (files|images|image|PDFs|PDF|GIF)|Use a list of lines( instead)?)$/ }).first().click();
      await page.waitForTimeout(700);
      const done = new Set();
      const round = async () => {
        const all = page.locator('input[type="range"]:visible:enabled');
        for (let i = 0; i < (await all.count()); i++) {
          const one = all.nth(i);
          const name = await one.evaluate((el) => el.getAttribute("aria-label") || [...(el.labels ?? [])].map((l) => l.textContent).join(" ").trim());
          const key = name.replace(/\d+/g, "#");
          if (!name) problems.push(`${tool.id}: a slider has no name`);
          if (done.has(key)) continue;
          done.add(key);
          seen.push(`${tool.id}: ${name}`);
          await tryOne(page, one, name, tool.id).catch((e) => problems.push(`${tool.id}: "${name}" ${e.message.split("\n")[0]}`));
        }
      };
      await round();
      for (const closed of await page.locator("details:not([open]) > summary:visible").all()) await closed.click().catch(() => {});
      await round();
      // Each choice can bring its own settings. Choices are tried one after the other.
      const choices = page.locator('main input[type="radio"]:visible:enabled, main [role="radio"]:visible, main [role="tab"]:visible, main input[type="checkbox"]:visible:enabled, main [role="switch"]:visible');
      const count = Math.min(await choices.count(), 60);
      for (let i = 0; i < count; i++) {
        const choice = choices.nth(i);
        if (!(await choice.isVisible().catch(() => false))) continue;
        await choice.click({ timeout: 700, force: true }).catch(() => {});
        await page.waitForTimeout(40);
        await round();
      }
    } catch (e) {
      problems.push(`${tool.id}: ${e.message.split("\n").slice(0, 12).join(" ")}`);
    }
  }
  }));
} finally {
  await browser.close();
  server.close();
}
if (process.env.FILEWIRL_LIST) console.log(seen.join("\n"));
if (problems.length) {
  console.error([...new Set(problems)].join("\n"));
  console.error(`${new Set(problems).size} problems with ${seen.length} sliders in ${tools.length} tools.`);
  process.exit(1);
}
console.log(`✓ Sliders: ${seen.length} in ${tools.length} tools answer clicks, drags, keys and resets`);
