// Going quickly from file to file ends on the last one: each reply about a file carries
// that file's own content, the file left behind answers last, and the preview must then
// look exactly as it does after one calm click.
//
//   node scripts/check-quick-switch.mjs
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve } from "node:path";
import { chromium, firefox, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import registry from "../apps/studio/src/toolRegistry.json" with { type: "json" };
import { settled, within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? `${root}/apps/studio/dist`);
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".wasm": "application/wasm" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  try { res.setHeader("content-type", types[extname(path)] ?? "application/octet-stream"); res.end(await readFile(path)); } catch { res.writeHead(404).end(); }
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const base = `http://127.0.0.1:${server.address().port}`;

const tools = ["convert", "pdf-text", "data-format", "sheet-convert", "audio-convert", "video-convert"].map((id) => registry.find((t) => t.id === id));
const problems = [];
const name = process.env.FILEWIRL_TEST_BROWSER ?? "webkit";
const browser = await { chromium, firefox, webkit }[name].launch();
try {
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, reducedMotion: "reduce", locale: "en-US" });
  await context.addInitScript(toolDoubles);
  await context.addInitScript(() => {
    const real = window.__TAURI_INTERNALS__.invoke;
    window.__hurry = false;
    window.__asked = new Set();
    const number = (id) => [...String(id)].reduce((n, c) => n * 31 + c.charCodeAt(0), 7) % 89;
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (!/^(preview_(image|text|table)|document_(layout|pages)|media_preview)$/.test(command)) return real(command, args);
      const id = args.id, n = number(id), wait = window.__hurry && id !== window.__last ? 1100 : 0;
      window.__asked.add(id);
      window.__current = id;
      if (wait) await new Promise((r) => setTimeout(r, wait));
      let reply = await real(command, args);
      if (command === "preview_image") return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${600 + n}" height="400"><rect width="100%" height="100%" fill="hsl(${n * 4} 60% 50%)"/></svg>`)}`;
      if (command === "document_layout") return reply.map(() => [500 + n, 700]);
      if (command === "media_preview") return { ...reply, seconds: 60 + n };
      return JSON.parse(JSON.stringify(reply).replace(/North|revenue/g, (word) => `${word}${n}`));
    };
  });
  const page = await context.newPage();
  page.setDefaultTimeout(5000);
  const shown = () => page.evaluate(() => {
    const pane = document.querySelector(".tw-pane-body") ?? document.querySelector("main");
    const drawn = [...pane.querySelectorAll("img, .page, [data-page]")].map((el) => `${(el.currentSrc || el.src || "").slice(-400)} ${Math.round(el.getBoundingClientRect().width)}x${Math.round(el.getBoundingClientRect().height)}`);
    return pane.innerText.replace(/\s+/g, " ") + "\n" + drawn.join("\n");
  });
  for (const tool of tools) {
    await page.goto(base);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await page.evaluate((id) => (window.__tool = id), tool.id);
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
    await page.keyboard.press("Enter");
    await page.getByRole("heading", { level: 1, name: tool.title }).waitFor();
    await page.locator("main :is(button.choose, button.text-link):visible").filter({ hasText: /^Choose (files|images|PDFs)$/ }).first().click();
    const chips = page.locator("main button[aria-pressed].chip, main .chips button[aria-pressed], main [class*=chip] button[aria-pressed], main button[class*=chip][aria-pressed]");
    await chips.nth(1).waitFor();
    const calm = [];
    for (const i of [0, 1]) { await chips.nth(i).click(); calm.push(await settled(shown)); }
    if (calm[0] === calm[1]) { problems.push(`${tool.id}: both files look the same, so this proves nothing`); continue; }
    if ((await page.evaluate(() => window.__asked.size)) < 2) { problems.push(`${tool.id}: the preview never asked about the second file`); continue; }
    for (const last of [0, 1]) {
      // The other file is asked about first and answers last. A click every 260 ms is
      // slower than the pause the previews make before they ask.
      await chips.nth(last).evaluate((el) => el.click());
      await page.waitForTimeout(400);
      await page.evaluate(() => (window.__last = window.__current));
      await page.evaluate(() => (window.__hurry = true));
      for (const i of [1 - last, last]) { await chips.nth(i).evaluate((el) => el.click()); await page.waitForTimeout(260); }
      await page.waitForTimeout(1500);
      await page.evaluate(() => (window.__hurry = false));
      if ((await chips.nth(last).getAttribute("aria-pressed")) !== "true") problems.push(`${tool.id}: the last chip pressed is not the one marked`);
      await within(3000, async () => (await shown()) === calm[last]);
      const now = await shown();
      if (now !== calm[last]) {
        const at = [...now].findIndex((c, k) => c !== calm[last][k]);
        problems.push(`${tool.id}: after quick changes the preview of file ${last + 1} differs${now === calm[1 - last] ? " and is the other file's" : ""}: “${now.slice(Math.max(0, at - 30), at + 50)}” for “${calm[last].slice(Math.max(0, at - 30), at + 50)}”`);
      }
    }
  }
} finally {
  await browser.close();
  server.close();
}
if (problems.length) { console.error(problems.join("\n")); process.exit(1); }
console.log(`✓ Quick changes of file end on the last one in ${tools.length} tools (${name})`);
