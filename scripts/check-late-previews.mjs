// A preview that answers after its result was closed must not raise an error.
//
//   node scripts/check-late-previews.mjs        FILEWIRL_TEST_BROWSER=webkit …
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, resolve } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";

const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(import.meta.dirname, "../apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2" };
const server = createServer(async (req, res) => {
  const path = new URL(req.url, "http://x").pathname;
  const body = path.includes("..") ? null : await readFile(join(web, path === "/" ? "index.html" : path)).catch(() => null);
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path) || ".html"] ?? "application/octet-stream" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch();
const errors = [];
try {
  for (const [id, title, name] of [["document-convert", "Convert documents", "report.docx"], ["ocr", "OCR", "report.pdf"], ["document-convert", "Convert documents", "report.txt"], ["audio-convert", "Convert audio", "song.mp3"]]) {
    for (const answer of ["fails", "arrives"]) {
      const page = await browser.newPage({ viewport: { width: 1160, height: 780 } });
      page.on("pageerror", (e) => errors.push(`${id} (${name}, the preview ${answer}): ${e.message}`));
      await page.addInitScript(toolDoubles);
      await page.goto(`http://127.0.0.1:${server.address().port}`);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate((id) => (window.__tool = id), id);
      const shown = JSON.parse(await readFile(resolve(import.meta.dirname, "../apps/studio/src/toolRegistry.json"), "utf8")).find((t) => t.id === id).title ?? title;
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(shown);
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { level: 1, name: shown }).waitFor();
      await page.locator("main button.choose:visible").first().click();
      const run = page.locator(".tool-action-bar button.primary:visible").first();
      await run.waitFor();
      await page.waitForTimeout(500);
      await page.evaluate(([name, fails]) => {
        const native = window.__TAURI_INTERNALS__, invoke = native.invoke;
        window.__waiting = [];
        native.invoke = async (command, args, options) => {
          if (/^(preview_bytes|preview_text|document_layout|media_preview)$/.test(command)) {
            await new Promise((go) => window.__waiting.push(go));
            if (fails) throw "The file is no longer there.";
          }
          const reply = await invoke(command, args, options);
          if (command === "run_file_tool") reply.outputs = [{ ...reply.outputs[0], name }];
          return reply;
        };
      }, [name, answer === "fails"]);
      await run.click();
      await page.waitForFunction(() => window.__waiting.length, null, { timeout: 5000 }).catch(async () => { throw Error(`${id} ${name}: no preview was asked for; the page says ${(await page.locator("main .tw-settings, main .tool-action-bar").allInnerTexts()).join(" ").slice(0, 400)}`); });
      await page.getByRole("button", { name: "Change settings and run again" }).click();
      await page.evaluate(() => window.__waiting.forEach((go) => go()));
      await page.waitForTimeout(150);
      await page.close();
    }
  }
} finally {
  await browser.close();
  server.close();
}
assert.deepEqual(errors, []);
console.log("Late previews: a reply after the result was closed changes nothing and raises no error.");
