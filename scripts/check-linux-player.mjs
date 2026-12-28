// Linux plays no recording from the app's own scheme: WebKitGTK gives the address to GStreamer, which
// can't open it. The page then fetches the file by its id and plays its own copy, and lets it go again.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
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
const LINUX = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";

/** Answers `media_bytes` as the app does: a real recording, in pieces, by id. */
const recordings = () => {
  const native = window.__TAURI_INTERNALS__, answer = native.invoke, rate = 8000;
  const wave = (seconds) => {
    const samples = rate * seconds, view = new DataView(new ArrayBuffer(44 + samples * 2));
    const text = (at, s) => [...s].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0)));
    text(0, "RIFF"); view.setUint32(4, 36 + samples * 2, true); text(8, "WAVEfmt "); view.setUint32(16, 16, true);
    view.setUint16(20, 1, true); view.setUint16(22, 1, true); view.setUint32(24, rate, true); view.setUint32(28, rate * 2, true);
    view.setUint16(32, 2, true); view.setUint16(34, 16, true); text(36, "data"); view.setUint32(40, samples * 2, true);
    for (let i = 0; i < samples; i++) view.setInt16(44 + i * 2, Math.sin(i / 3) * 6000, true);
    return view.buffer;
  };
  const files = {};
  window.__asked = [];
  window.__held = 0;
  const make = URL.createObjectURL, drop = URL.revokeObjectURL;
  URL.createObjectURL = (b) => (window.__held++, make.call(URL, b));
  URL.revokeObjectURL = (u) => (window.__held--, drop.call(URL, u));
  native.invoke = async (command, args, ...rest) => {
    if (command !== "media_bytes") return answer(command, args, ...rest);
    window.__asked.push([args.id, args.from]);
    if (window.__large) throw "This recording is too large to play here. It is still processed in full.";
    // Every file has its own length, so a mix-up shows.
    const file = (files[args.id] ??= wave(3 + Object.keys(files).length));
    await new Promise((r) => setTimeout(r, window.__slow ?? 5));
    return file.slice(args.from, args.from + 20_000);
  };
};

async function open(browser, userAgent, set = {}) {
  const context = await browser.newContext({ viewport: { width: 1180, height: 780 }, reducedMotion: "reduce", locale: "en-US", ...(userAgent ? { userAgent } : {}) });
  await context.addInitScript(toolDoubles);
  await context.addInitScript(recordings);
  await context.addInitScript((given) => Object.assign(window, given), set);
  const page = await context.newPage();
  await page.goto(base);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  await page.evaluate(() => (window.__tool = "audio-convert"));
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Convert audio");
  await page.keyboard.press("Enter");
  await page.locator("main button.choose:visible").first().click();
  await page.locator(".media-preview").first().waitFor();
  return page;
}
const player = (page) => page.evaluate(() => { const a = document.querySelector("main audio"); return a ? { ready: a.readyState, src: a.src.slice(0, 5), seconds: a.duration } : null; });
const refusal = (page) => page.locator(".media-preview .help").first().innerText().catch(() => "");

async function run(name) {
  const browser = await { chromium, webkit }[name].launch();
  try {
    await Promise.all([
      (async () => {
        const page = await open(browser, LINUX);
        assert(await within(6000, async () => (await player(page))?.ready >= 1), `${name}: a recording does not play on Linux: ${await refusal(page)}`);
        assert.equal((await player(page)).src, "blob:");
        const asked = await page.evaluate(() => window.__asked);
        assert(asked.length > 2 && asked[0][1] === 0, `${name}: read in ${asked.length} pieces`);
        assert(await page.getByRole("button", { name: "Play", exact: true }).isVisible(), `${name}: no Play button`);
        // Another file: its own recording, and the first is let go.
        const first = (await player(page)).seconds;
        const other = page.locator(".tw-tray [role=option], .tw-tray button[aria-pressed], .tw-tray .tw-item").nth(1);
        if (await other.count()) {
          await other.click();
          assert(await within(6000, async () => { const now = await player(page); return now?.ready >= 1 && now.seconds !== first; }), `${name}: the second file did not load`);
          assert(await within(2000, () => page.evaluate(() => window.__held === 1)), `${name}: an earlier recording is still held`);
        } else throw new Error(`${name}: found no second file to choose`);
      })(),
      (async () => {
        const page = await open(browser, LINUX, { __large: true });
        assert(await within(6000, async () => /too large to play here/.test(await refusal(page))), `${name}: a large file gives “${await refusal(page)}”`);
      })(),
      (async () => {
        // Elsewhere the window plays the scheme itself, and a failure means the format.
        const page = await open(browser, name === "webkit" ? undefined : "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/140.0 Safari/537.36");
        assert(await within(6000, async () => /can’t play this audio format/.test(await refusal(page))), `${name}: says “${await refusal(page)}”`);
        assert.deepEqual(await page.evaluate(() => window.__asked), [], `${name}: read a whole file for nothing`);
      })(),
    ]);
  } finally {
    await browser.close();
  }
}
const names = process.env.FILEWIRL_TEST_BROWSER ? [process.env.FILEWIRL_TEST_BROWSER].filter((n) => n !== "firefox") : ["chromium", "webkit"];
try { for (const name of names) await run(name); } finally { server.close(); }
console.log(`Recordings play on Linux from the page's own copy, in ${names.join(" and ")}.`);
