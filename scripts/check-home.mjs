// Home, search palette and mixed-selection contracts with IPC doubles. Native
// file handling is verified separately in the installed app; these checks
// establish what the page does with each native answer.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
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
const axe = async (page) => {
  const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
  assert.deepEqual(found.map((v) => v.id), [], JSON.stringify(found.map((v) => v.nodes.map((n) => n.target))));
};
const noOverflow = async (page, where) => assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false, `${where} overflows`);

let browser;
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  for (const width of [1440, 900, 390])
    for (const theme of ["light", "dark"]) {
      const context = await browser.newContext({ viewport: { width, height: width < 600 ? 820 : 900 }, colorScheme: theme, reducedMotion: "reduce" });
      await context.addInitScript(() => {
        const file = (id, name) => ({ id, name, info: { format: "png", width: 640, height: 480, bytes: 1000, alpha: true, icc: false, editable: true } });
        window.__choice = { kind: "chosen", files: [file("a", "beach.png"), file("b", "tower.png")], pdfs: 2, skipped: ["notes.txt"] };
        window.__pdfSelection = [];
        const pdf = (id, name) => ({ id, name, info: { pages: 1, version: "1.7", bytes: 1000, title: null, author: null, subject: null, keywords: null, creator: null, producer: null, xmp: false, outlines: false, forms: false, tagged: false, protected: false, links: false, sizes: [[595, 842, 0]] } });
        try { localStorage.setItem("filewirl-welcomed-v1", "yes"); } catch {}
        window.__TAURI_INTERNALS__ = {
          metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
          transformCallback: () => 1,
          unregisterCallback: () => {},
          invoke: async (command, args) => {
            (window.__calls ??= []).push([command, args]);
            if (command === "subscribe_image_drop") { window.__dropUpdates = args.updates; return null; }
            if (command === "subscribe_pdf_drop") { window.__pdfDropUpdates = args.updates; return null; }
            if (command === "enable_pdf_drop") { if (args.enabled && window.__pdfSelection.length && !window.__pdfDelivered) { window.__pdfDelivered = true; window.__pdfDropUpdates?.onmessage?.({ state: "accepted", choice: { documents: window.__pdfSelection, rejected: [] } }); } return null; }
            if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
            if (command === "choose_any_files") { window.__pdfSelection = [pdf("p1", "report.pdf"), pdf("p2", "notes.pdf")]; window.__pdfDelivered = false; return window.__choice; }
            if (command === "compatible_image_tools") return ["convert", "compress", "resize", "combine", "images-pdf", "metadata", "crop", "split"];
            if (command === "pdf_selection") return window.__pdfSelection;
            if (command === "file_selection" || command === "utility_selection") return [];
            if (command === "history_list") return { enabled: true, retention_days: 30, available: true, entries: [
              { id: "h1", at_ms: Date.now() - 120000, operation: "compress", title: "Compress images", files: 4, failed: 0, cancelled: false, input_formats: ["jpeg"], output_formats: ["jpeg"], input_bytes: 10, output_bytes: 5, folder: null, outputs: [], settings: null },
            ] };
            return null;
          },
        };
      });
      const page = await context.newPage(), errors = [];
      page.on("pageerror", (e) => errors.push(e.message));
      await page.goto(base);
      await page.waitForLoadState("networkidle");
      const title = page.getByRole("heading", { name: "What would you like to do?", exact: true });
      await title.waitFor();
      // Category pages list their own tools and genuine cross-format ones
      // only (regression: Images once listed audio, video and document tools).
      if (width >= 900) for (const [page_, own, foreign] of [
        ["Images", ["Convert images", "Images to PDF", "PDF to images"], ["Convert audio", "Convert video", "Convert documents", "Create an archive", "Convert data files", "Verify a file", "Merge PDFs"]],
        ["PDF", ["Merge PDFs", "Images to PDF"], ["Convert images", "Convert audio", "Create an archive"]],
        ["Audio", ["Convert audio", "Video to audio"], ["Convert images", "Convert video", "Merge PDFs"]],
        ["Presentations", ["Convert presentations"], ["Convert images", "Convert audio", "Merge CSV files"]],
      ]) {
        await page.getByRole("navigation", { name: "File tools" }).getByRole("button", { name: page_, exact: true }).click();
        const catalog = page.getByRole("region", { name: "Available tools" });
        for (const name of own) await catalog.getByRole("button", { name, exact: true }).first().waitFor();
        for (const name of foreign) assert.equal(await catalog.getByRole("button", { name, exact: true }).count(), 0, `${name} listed on ${page_}`);
      }
      await page.keyboard.press("Control+1");
      await title.waitFor();
      // Recent History is local and repeatable from Home.
      await page.getByRole("button", { name: /^Use Compress images again, 4 files processed 2 min ago$/ }).waitFor();
      await noOverflow(page, `Home ${width} ${theme}`);
      await axe(page);

      // ⌘/Ctrl K on Home focuses the prominent search; arrows and Enter open a tool with understood settings.
      await page.keyboard.press("Control+k");
      const search = page.getByRole("combobox", { name: "Find the right tool" });
      assert.equal(await search.evaluate((el) => el === document.activeElement), true);
      await page.keyboard.type("resize to 1920x1080");
      assert.match((await page.getByRole("option").first().textContent()).trim(), /^Resize images.*Fit 1920 × 1080/);
      assert.equal(await search.getAttribute("aria-expanded"), "true");
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { name: "Resize images", exact: true, level: 1 }).waitFor();
      await page.getByText(/fitting within 1920 × 1080 px/).first().waitFor({ state: "attached" });
      // Back returns to Home.
      await page.getByRole("button", { name: "Go back", exact: true }).click();
      await title.waitFor();

      // Example requests fill the search and show what they would open.
      await page.getByRole("group", { name: "Example requests" }).getByRole("button", { name: "merge pdfs", exact: true }).click();
      assert.equal(await search.inputValue(), "merge pdfs");
      assert.match((await page.getByRole("option").first().textContent()).trim(), /^Merge PDFs/);
      await search.fill("");

      // Home search also reaches pages: a page named exactly leads the results.
      // A long result list must not be cut off by the banner around the field.
      await search.fill("pdf");
      // Not scrollIntoView: that would scroll the clipping banner itself.
      assert.equal(await page.locator(".hm-hero [role=listbox]").evaluate((list) => {
        const hero = list.closest(".hm-hero").getBoundingClientRect(), box = list.getBoundingClientRect();
        const y = hero.bottom + 12;
        return box.bottom <= hero.bottom || y >= innerHeight || list.contains(document.elementFromPoint(box.x + box.width / 2, y));
      }), true, "Home search results are hidden");
      await search.fill("settings");
      assert.match((await page.getByRole("option").first().textContent()).trim(), /^Settings/);
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { name: "Settings", exact: true, level: 1 }).waitFor();
      await page.getByRole("button", { name: "Go back", exact: true }).click();
      await title.waitFor();

      // The palette works from any page and lists recent tools when empty.
      await page.getByRole("button", { name: /^All \d+ tools$/ }).click();
      await page.getByRole("heading", { name: "All tools", exact: true, level: 1 }).waitFor();
      await page.keyboard.press("Control+k");
      const palette = page.getByRole("dialog", { name: "Search Filewirl" });
      await palette.getByText("Recent", { exact: true }).waitFor();
      assert.match((await palette.getByRole("option").first().textContent()).trim(), /^Resize images/);
      await axe(page);
      await page.keyboard.type("merg pdfs");
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("ArrowUp");
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { name: "Merge PDFs", exact: true, level: 1 }).waitFor();
      await palette.waitFor({ state: "hidden" });

      // Favourites made in the catalogue appear on Home immediately.
      await page.keyboard.press("Control+k");
      await palette.getByRole("combobox").fill("all tools");
      await page.keyboard.press("Enter");
      await page.getByRole("button", { name: "Favourite Watermark images", exact: true }).click();
      await page.keyboard.press("Control+1");
      await page.getByRole("region", { name: "Favourites" }).getByRole("button", { name: "Watermark images" }).waitFor();

      // A mixed choice is grouped: images open with suggestions, PDFs wait, other files are named.
      await page.getByRole("button", { name: "Choose files", exact: true }).click();
      await page.getByRole("heading", { name: "Suggested for these 2 images", exact: true }).waitFor();
      await page.getByText("2 PDFs from the same selection are ready in PDF tools.").waitFor();
      await page.locator("p:visible").filter({ hasText: "notes.txt was left out: it’s damaged or not a supported type." }).first().waitFor();
      await noOverflow(page, `Mixed selection ${width} ${theme}`);
      await axe(page);
      await page.getByRole("button", { name: "Open PDFs", exact: true }).click();
      await page.getByRole("heading", { name: "PDF tools", exact: true, level: 1 }).waitFor();
      await page.getByRole("list", { name: "Selected PDFs" }).getByRole("listitem").first().waitFor();
      // Images stay selected when the user returns to image tools.
      await page.keyboard.press("Control+2");
      await page.getByRole("heading", { name: "Suggested for these 2 images", exact: true }).waitFor();
      assert.equal(await page.getByText(/ready in PDF tools/).count(), 0);
      // Search knows the selection: tools that can't open these images say so.
      await page.keyboard.press("Control+k");
      await palette.getByRole("combobox").fill("merge pdfs");
      await palette.getByRole("option", { name: /^Merge PDFs.*Doesn’t open the selected files/ }).waitFor();
      await palette.getByRole("combobox").fill("compress");
      assert.match((await palette.getByRole("option").first().textContent()).trim(), /^Compress images/);
      await axe(page);
      await page.keyboard.press("Escape");
      await palette.waitFor({ state: "hidden" });

      // The selection is summarised in the heading: expand it, drop one file, then clear.
      // The "left out" warning stays until dismissed, as a warning should; dismiss it like a user would.
      for (const close of await page.getByRole("region", { name: "Notifications" }).getByRole("button", { name: /^Dismiss/ }).all()) await close.click();
      const summary = page.getByRole("button", { name: "2 images selected", exact: true });
      await summary.click();
      assert.equal(await summary.getAttribute("aria-expanded"), "true");
      const details = page.getByRole("list", { name: "Selected images" });
      assert.equal(await details.getByRole("listitem").count(), 2);
      await axe(page);
      // The editor's Files panel lists the same files, so no second list follows there.
      await page.getByRole("button", { name: "Full image editor", exact: true }).click();
      await page.locator(".tw-tray").getByText("2 files", { exact: false }).first().waitFor({ state: "attached" });
      assert.equal(await summary.count(), 0);
      assert.equal(await page.locator(".selection-details").count(), 0);
      // Leaving closed the list; it opens again only when asked.
      await page.keyboard.press("Control+2");
      await summary.waitFor();
      assert.equal(await summary.getAttribute("aria-expanded"), "false");
      await summary.click();
      await details.getByRole("button", { name: "Remove tower.png from the selection", exact: true }).click();
      await page.getByRole("button", { name: "1 image selected", exact: true }).waitFor();
      await page.getByRole("heading", { name: "Suggested for this image", exact: true }).waitFor();
      await noOverflow(page, `Selection details ${width} ${theme}`);
      const before = (await page.evaluate(() => window.__calls.length));
      await page.getByRole("button", { name: "Clear", exact: true }).click();
      await page.getByText("Convert, refine and create. All on your computer.").waitFor();
      assert.equal(await page.getByRole("button", { name: /images? selected/ }).count(), 0);
      // Clearing only forgets the selection: nothing on disk, in History or in settings is touched.
      const after = (await page.evaluate(() => window.__calls.map(([c]) => c))).slice(before);
      assert.ok(after.includes("clear_selection"), after.join());
      assert.ok(!after.some((c) => /delete|remove|trash|history_clear|save/.test(c)), after.join());

      // A drop with only unsupported files explains itself without replacing anything.
      await page.keyboard.press("Control+1");
      await title.waitFor();
      await page.evaluate(() => window.__dropUpdates.onmessage({ state: "failed", message: "song.mp3 can’t be opened yet. Filewirl opens images and PDFs today." }));
      await page.getByRole("alert").getByText(/song\.mp3 can’t be opened yet/).waitFor();
      // A mixed drop behaves like a mixed choice.
      await page.evaluate(() => window.__dropUpdates.onmessage({ state: "accepted", files: window.__choice.files.slice(0, 1), pdfs: 1, skipped: [] }));
      await page.getByRole("heading", { name: "Suggested for this image", exact: true }).waitFor();
      await page.getByText("1 PDF from the same selection is ready in PDF tools.").waitFor();
      // The author link opens the fixed author page in the default browser, not inside Studio.
      if (width >= 900) {
        await page.getByRole("button", { name: "About Filewirl", exact: true }).first().click();
        const author = page.getByRole("dialog").getByRole("link", { name: "Rohit Kumar Pulamarasetty", exact: true });
        assert.equal(await author.getAttribute("href"), "https://filewirl.app/about#creator");
        const url = page.url();
        await author.click();
        assert.equal(page.url(), url);
        assert.deepEqual(await page.evaluate(() => window.__calls.at(-1)), ["open_author_page", {}]);
        await page.keyboard.press("Escape");
      }
      assert.deepEqual(errors, []);
      await context.close();
    }
  console.log("Home, search palette and mixed-selection contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
