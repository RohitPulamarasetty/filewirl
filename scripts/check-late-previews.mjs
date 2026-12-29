// Answers that come late change nothing that has moved on: the one about what the app was
// opened with, and a preview whose result was closed.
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
  // The window can be used before the app knows whether it was opened with files.
  {
    const page = await browser.newPage({ viewport: { width: 1160, height: 780 } });
    page.on("pageerror", (e) => errors.push(`start: ${e.message}`));
    await page.addInitScript(toolDoubles);
    await page.addInitScript(() => {
      const native = window.__TAURI_INTERNALS__, invoke = native.invoke;
      native.invoke = async (command, ...rest) => {
        if (command === "selection") await new Promise((go) => (window.__opened = go));
        // The first edit preview is still being made when the start goes on, which stops it.
        if (command === "cancel_job") window.__stop?.();
        if (command === "preview_edits" && !window.__stop) await new Promise((_, stop) => (window.__stop = () => stop("Cancelled.")));
        const reply = await invoke(command, ...rest);
        if (command === "subscribe_handoff") window.__started = true; // the last step of starting
        return reply;
      };
    });
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.waitForFunction(() => window.__opened);
    await page.evaluate(() => (window.__tool = "adjust"));
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Adjust colours");
    await page.keyboard.press("Enter");
    await page.locator("main button.choose:visible").filter({ hasText: /^Choose/ }).first().click();
    const looks = page.getByRole("group", { name: "Looks" });
    await looks.waitFor();
    await looks.getByRole("button", { name: "Dramatic", exact: true }).click();
    await page.waitForFunction(() => window.__stop);
    await page.evaluate(() => window.__opened());
    await page.waitForFunction(() => window.__started);
    await page.waitForTimeout(200);
    assert.ok(await looks.isVisible(), "starting up leaves the open tool and its pictures alone");
    // The preview that was stopped for it is made again, though no setting changed since.
    await page.getByText("Preview only. Nothing saved.").waitFor({ timeout: 5000 });
    await page.close();
  }
  // Images to PDF is a page of its own: the same late answer must not close it.
  {
    const page = await browser.newPage({ viewport: { width: 1160, height: 780 } });
    page.on("pageerror", (e) => errors.push(`images to PDF: ${e.message}`));
    await page.addInitScript(toolDoubles);
    await page.addInitScript(() => {
      const native = window.__TAURI_INTERNALS__, invoke = native.invoke;
      native.invoke = async (command, ...rest) => {
        if (command === "selection") await new Promise((go) => (window.__opened = go));
        const reply = await invoke(command, ...rest);
        if (command === "subscribe_handoff") window.__started = true;
        return reply;
      };
    });
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.waitForFunction(() => window.__opened);
    await page.evaluate(() => (window.__tool = "images-pdf"));
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill("Images to PDF");
    await page.keyboard.press("Enter");
    const title = page.getByRole("heading", { level: 1, name: "Images to PDF" });
    await title.waitFor();
    await page.locator("main button.choose:visible").filter({ hasText: /^Choose/ }).first().click();
    const size = page.getByRole("combobox", { name: "Page size" });
    await size.waitFor();
    await page.evaluate(() => window.__opened());
    await page.waitForFunction(() => window.__started);
    await page.waitForTimeout(200);
    assert.ok((await title.isVisible()) && (await size.isVisible()), "starting up leaves Images to PDF open");
    await page.close();
  }
  // Quick presses of the size keys count, though the window answers the first one last.
  {
    const page = await browser.newPage({ viewport: { width: 1160, height: 780 } });
    page.on("pageerror", (e) => errors.push(`size: ${e.message}`));
    await page.addInitScript(toolDoubles);
    await page.addInitScript(() => {
      const native = window.__TAURI_INTERNALS__, invoke = native.invoke;
      window.__sized = [];
      native.invoke = async (command, ...rest) => {
        if (command.endsWith("set_webview_zoom") && window.__hold) await new Promise((go) => window.__sized.push(go));
        const reply = await invoke(command, ...rest);
        if (command === "subscribe_handoff") window.__started = true;
        return reply;
      };
    });
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.waitForFunction(() => window.__started);
    await page.waitForTimeout(100);
    await page.evaluate(() => (window.__hold = true));
    const mod = (await page.evaluate(() => /Mac/.test(navigator.platform))) ? "Meta" : "Control";
    const size = () => page.evaluate(() => document.documentElement.dataset.interfaceScale);
    for (const wanted of ["1.1", "1.25"]) { await page.keyboard.press(`${mod}+Equal`); assert.equal(await size(), wanted); }
    await page.waitForFunction(() => window.__sized.length === 2);
    await page.evaluate(() => window.__sized[0]());
    await page.waitForTimeout(100);
    await page.keyboard.press(`${mod}+Equal`);
    assert.equal(await size(), "1.4", "a late answer does not undo a size step");
    await page.close();
  }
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
console.log("Late answers: starting up changes nothing on screen, quick size steps all count, a stopped preview is made again, and previews of closed results raise no error.");
