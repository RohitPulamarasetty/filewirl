// A file handed to a tool (file manager, drop on Home) must stay, even when it
// arrives before the screen's first look at the current list is answered, and
// when commands reach the app in another order: WebView2 sends each one as a
// request of its own, and one it asked about before can overtake a new one.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(import.meta.dirname, "../apps/studio/dist"));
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
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  for (const [title, name] of [["Convert data files", "handed.json"], ["Merge PDFs", "handed.pdf"]]) {
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, reducedMotion: "reduce" });
    await context.addInitScript((name) => {
      localStorage.setItem("filewirl-welcomed-v1", "yes");
      const data = { id: "a", name, report: { family: "data", format: "json", bytes: 9, details: [], items: [] } };
      const pdf = { id: "a", name, info: { pages: 1, bytes: 9, encrypted: false, sizes: [[200, 200, 0]] } };
      const isPdf = name.endsWith(".pdf");
      const channels = {};
      let sent = false;
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
        transformCallback: () => 1,
        unregisterCallback: () => {},
        convertFileSrc: (id, scheme) => `${scheme}://localhost/${id}`,
        invoke: async (command, args) => {
          if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
          if (command === "file_selection" || command === "pdf_selection") {
            // Answered late, with the list as it was when asked.
            await new Promise((r) => setTimeout(r, 400));
            return [];
          }
          if (command === "utility_selection") return [];
          if (command === "subscribe_file_drop" || command === "subscribe_pdf_drop") {
            await new Promise((r) => setTimeout(r, 150));
            channels[command === "subscribe_pdf_drop" ? "pdf" : "files"] = args.updates;
          }
          const wanted = isPdf ? "enable_pdf_drop" : "enable_file_drop";
          if (command === wanted && args.enabled && !sent) {
            sent = true;
            // Without a listener the files have nowhere to go.
            if (channels[isPdf ? "pdf" : "files"]) setTimeout(() => channels[isPdf ? "pdf" : "files"].onmessage(isPdf
              ? { state: "accepted", choice: { documents: [pdf], rejected: [] } }
              : { state: "accepted", choice: { files: [data], rejected: [] } }), 20);
          }
          if (command === "history_list") return { enabled: false, retention_days: 30, available: true, entries: [] };
          return null;
        },
      };
    }, name);
    const page = await context.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(title);
    await page.keyboard.press("Enter");
    await page.getByText(name).first().waitFor({ timeout: 5000 });
    await page.waitForTimeout(800);
    assert.ok(await page.getByText(name).first().isVisible(), `${title}: the handed file was wiped`);
    await context.close();
  }
} finally {
  await browser?.close();
  server.close();
}
console.log("Files handed to a tool stay on screen.");
