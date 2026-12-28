// Every tool in the registry opens from All tools into its own screen, with no
// script error, no accessibility violation and no sideways scrolling. Native
// answers are doubles; what each tool saves is verified by the engine sweeps.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { misnamed } from "./ui-names.mjs";
import { within } from "./ui-wait.mjs";
const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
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
let browser;
const problems = [];
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  for (const [width, theme] of [[1280, "light"], [900, "dark"], [390, "light"]]) {
    const context = await browser.newContext({ viewport: { width, height: 820 }, colorScheme: theme, reducedMotion: "reduce" });
    await context.addInitScript(() => {
      localStorage.setItem("filewirl-welcomed-v1", "yes");
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
        transformCallback: () => 1,
        unregisterCallback: () => {},
        convertFileSrc: (id, scheme) => `${scheme}://localhost/${id}`,
        invoke: async (command) => {
          if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
          if (["file_selection", "pdf_selection", "utility_selection"].includes(command)) return [];
          if (command === "history_list") return { enabled: false, retention_days: 30, available: true, entries: [] };
          if (command === "audio_outputs") return ["wav", "flac", "mp3", "opus", "m4a"];
          if (command === "video_outputs") return ["webm", "mkv", "mp4", "gif"];
          if (command === "system_video_outputs") return [];
          if (command === "video_codecs") return ["hevc", "prores"];
          return null;
        },
      };
    });
    const page = await context.newPage();
    let errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    for (const tool of registry) {
      const where = `${tool.id} at ${width} ${theme}`;
      errors = [];
      await page.keyboard.press("Control+k");
      const box = page.getByRole("combobox", { name: "Find the right tool" }).last();
      await box.fill(tool.title);
      await page.keyboard.press("Enter");
      await within(5000, async () => (await page.locator("h1:visible").first().textContent().catch(() => ""))?.trim() === tool.title);
      const heading = (await page.locator("h1:visible").first().textContent({ timeout: 5000 }).catch(() => ""))?.trim();
      if (heading !== tool.title) problems.push(`${where}: opened under “${heading}”`);
      if (await page.evaluate(() => document.documentElement.scrollWidth > innerWidth + 1)) problems.push(`${where}: scrolls sideways`);
      const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
      for (const v of found) problems.push(`${where}: ${v.id} ${v.nodes.slice(0, 3).map((n) => n.target).join(" ")}`);
      for (const m of await misnamed(page)) problems.push(`${where}: a control ${m}`);
      for (const e of errors) problems.push(`${where}: ${e}`);
      if (width === 1280 && process.env.FILEWIRL_PRINT_HEADINGS) console.log(tool.id, "->", heading);
    }
    await context.close();
  }
} finally {
  await browser?.close();
  server.close();
}
assert.deepEqual(problems, []);
console.log(`All ${registry.length} tools open cleanly at three widths.`);
