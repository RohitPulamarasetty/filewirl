// Home, search palette and mixed-selection contracts with IPC doubles. Native
// file handling is verified separately in the installed app; these checks
// establish what the page does with each native answer.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { misnamed } from "./ui-names.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { soon } from "./ui-wait.mjs";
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
let shot = 0;
const registry = JSON.parse(await readFile(resolve(import.meta.dirname, "../apps/studio/src/toolRegistry.json"), "utf8"));
const axe = async (page) => {
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/home-${String(shot++).padStart(2, "0")}.png` });
  const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
  assert.deepEqual(found.map((v) => v.id), [], JSON.stringify(found.map((v) => v.nodes.map((n) => n.target))));
  assert.deepEqual(await misnamed(page), []);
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
            if (command === "subscribe_handoff") { window.__handoff = args.updates; return null; }
            if (command === "accept_handoff") { if (window.__slow) { args.progress.onmessage({ completed: 120, total: 800 }); await new Promise((r) => (window.__stop = r)); window.__slow = false; window.__pending = null; } const next = window.__pending ?? null; window.__pending = null; return next; }
            if (command === "choose_any_folder") {
              const inputs = Array.from({ length: 40 }, (_, i) => ({ name: `take ${i + 1}.wav`, format: "wav", category: "audio" })).concat({ name: "lyrics.txt", format: "txt", category: "documents" });
              window.__pending = { tool: null, files: null, pdfs: 0, others: 41, skipped: [], more: false, inputs, folders: [{ name: "Album", files: 41, bytes: 52_428_800 }], problems: ["The folder “Private” inside Album couldn’t be opened."] };
              setTimeout(() => window.__handoff.onmessage(null));
              return { kind: "routed" };
            }
            if (command === "cancel_handoff") { window.__stop?.(); return null; }
            if (command === "choose_any_files") {
              const chosen = window.__choice, documents = window.__imagesOnly ? [] : [pdf("p1", "report.pdf"), pdf("p2", "notes.pdf")];
              window.__pdfSelection = documents;
              window.__pdfDelivered = false;
              window.__pending = { tool: null, files: chosen.files, pdfs: documents.length, others: 0, skipped: chosen.skipped, more: false,
                inputs: [...chosen.files.map((f) => ({ name: f.name, format: "png", category: "images" })), ...documents.map((d) => ({ name: d.name, format: "pdf", category: "pdf" }))] };
              setTimeout(() => window.__handoff.onmessage(null));
              return { kind: "routed" };
            }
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
      // Every registered tool is on its category's page (regression: six PDF
      // tools, signing among them, had no shelf and never appeared).
      if (width >= 1400) for (const [category, name] of [["images", "Images"], ["pdf", "PDF"], ["documents", "Documents"], ["presentations", "Presentations"], ["spreadsheets", "Spreadsheets"], ["data", "Data and text"], ["archives", "Archives"], ["audio", "Audio"], ["video", "Video"], ["utilities", "File utilities"]]) {
        await page.getByRole("navigation", { name: "File tools" }).getByRole("button", { name, exact: true }).click();
        const catalog = page.getByRole("region", { name: "Available tools" }).filter({ visible: true });
        await catalog.first().waitFor();
        const shown = await catalog.locator(".catalog-tool strong").evaluateAll((all) => all.map((e) => e.firstChild.textContent.trim()));
        const missing = registry.filter((t) => t.categories.includes(category) && !shown.includes(t.title)).map((t) => t.title);
        assert.deepEqual(missing, [], `missing from the ${name} page`);
        assert.equal(new Set(shown).size, shown.length, `${name} lists a tool twice`);
        if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/page-${category}-${theme}.png` });
      }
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
      await page.getByRole("button", { name: /^Use again: Compress images, 4 files processed 2 min ago$/ }).waitFor();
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

      // A mixed choice asks which files to work on; it never opens a tool by itself.
      await page.getByRole("button", { name: "Choose files", exact: true }).click();
      await page.getByRole("heading", { name: "Opened files", exact: true, level: 1 }).waitFor();
      const images = page.getByRole("region", { name: "Images" }), pdfs = page.locator(".opened-file-group").filter({ has: page.getByRole("heading", { name: /^PDF/ }) });
      await images.getByText("beach.png").waitFor();
      await pdfs.getByText("report.pdf").waitFor();
      await page.locator("p:visible").filter({ hasText: "notes.txt was left out: it’s damaged or not a supported type." }).first().waitFor();
      await noOverflow(page, `Mixed selection ${width} ${theme}`);
      await axe(page);
      // Choosing a suggestion opens that tool with its files.
      await pdfs.getByRole("button", { name: "Merge PDFs", exact: true }).click();
      await page.getByRole("heading", { name: "Merge PDFs", exact: true, level: 1 }).waitFor();
      await page.getByText("report.pdf").first().waitFor();
      // A single kind opens its tool list with the files loaded.
      await page.keyboard.press("Control+1");
      await title.waitFor();
      await page.evaluate(() => { window.__choice = { files: window.__choice.files, pdfs: 0, skipped: [] }; window.__imagesOnly = true; });
      await page.getByRole("button", { name: "Choose files", exact: true }).click();
      await page.getByRole("heading", { name: "Suggested for these 2 images", exact: true }).waitFor();

      // A folder opens the same way, says what it held and what was left out.
      await page.keyboard.press("Control+1");
      await title.waitFor();
      await page.getByRole("button", { name: "Choose a folder", exact: true }).click();
      await page.getByRole("heading", { name: "Opened files", exact: true, level: 1 }).waitFor();
      await page.getByText("From Album (41 files, 52 MB).").waitFor();
      await page.locator("p:visible").filter({ hasText: "The folder “Private” inside Album couldn’t be opened." }).first().waitFor();
      await page.getByText("and 28 more", { exact: true }).waitFor();
      await noOverflow(page, `Opened folder ${width} ${theme}`);
      await axe(page);
      // Reading a large one shows how far it is and can be stopped.
      await page.keyboard.press("Control+1");
      await title.waitFor();
      await page.evaluate(() => (window.__slow = true));
      await page.getByRole("button", { name: "Choose a folder", exact: true }).click();
      await page.getByText("Reading 120 of 800 files…").waitFor();
      await page.getByRole("banner").or(page.locator("main")).first().getByRole("button", { name: "Cancel", exact: true }).click();
      await page.getByText("Reading 120 of 800 files…").waitFor({ state: "detached" });
      await title.waitFor();

      // A drop with only unsupported files explains itself without replacing anything.
      await page.keyboard.press("Control+1");
      await title.waitFor();
      // On Home the host is asked to route drops to the chooser.
      assert.equal(await page.evaluate(() => window.__calls.filter(([c]) => c === "enable_image_drop").at(-1)[1].catalog), true);
      await page.evaluate(() => window.__dropUpdates.onmessage({ state: "failed", message: "song.mp3 can’t be opened yet. Filewirl opens images and PDFs today." }));
      await page.getByRole("alert").getByText(/song\.mp3 can’t be opened yet/).waitFor();
      // The author link opens the fixed author page in the default browser, not inside Studio.
      if (width >= 900) {
        await page.getByRole("button", { name: "About Filewirl", exact: true }).first().click();
        const author = page.getByRole("dialog").getByRole("link", { name: "Rohit Kumar Pulamarasetty", exact: true });
        assert.equal(await author.getAttribute("href"), "https://filewirl.app/about#creator");
        const url = page.url();
        await author.click();
        assert.equal(page.url(), url);
        await soon(() => page.evaluate(() => window.__calls.at(-1)), ["open_author_page", {}]);
        await page.keyboard.press("Escape");
      }
      // A tool left mounted in the background must not reshape other pages.
      await page.keyboard.press("Control+1");
      await title.waitFor();
      await page.keyboard.press("Control+k");
      await search.fill("merge pdfs");
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { name: "Merge PDFs", exact: true, level: 1 }).waitFor();
      await page.keyboard.press("Control+k");
      await palette.getByRole("combobox").fill("settings");
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { name: "Settings", exact: true, level: 1 }).waitFor();
      assert.equal(await page.locator(".settings-layout").evaluate((el) => getComputedStyle(el).display), "grid");
      assert.deepEqual(errors, []);
      await context.close();
    }
  // Home, Settings and About use the whole window, with even side space, on a
  // first launch too; and what stands in About's update box is centred.
  await Promise.all([1160, 1440, 1720, 2050, 2560].map(async (width) => {
    const context = await browser.newContext({ viewport: { width, height: 900 }, reducedMotion: "reduce" });
    await context.addInitScript(() => {
      localStorage.setItem("filewirl-welcomed-v1", "yes");
      const answers = { selection: { files: [], smoke: false, checksum: false, host_settings: true }, app_version: "0.0.1", check_for_updates: { current: "0.0.1", newer: false, latest: null } };
      window.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } }, transformCallback: () => 1, unregisterCallback: () => {}, invoke: async (command) => answers[command] ?? null };
    });
    const page = await context.newPage();
    await page.goto(base);
    const fills = async (inner, outer) => {
      const [a, b] = await Promise.all([page.locator(inner).first().boundingBox(), page.locator(outer).first().boundingBox()]);
      const left = a.x - b.x, right = b.x + b.width - a.x - a.width;
      assert.ok(left <= 76 && Math.abs(left - right) <= 16, `${inner} leaves ${left} and ${right} px at ${width}`);
    };
    await page.locator(".hm-hero").waitFor();
    await fills(".hm-hero", "main");
    await fills(".hm-bento", "main");
    await noOverflow(page, `Home at ${width}`);
    await page.getByRole("button", { name: "Settings", exact: true }).first().click();
    await page.locator(".settings-layout").waitFor();
    const right = await page.evaluate(() => document.querySelector("main").getBoundingClientRect().right - document.querySelector(".pref-group:not([hidden])").getBoundingClientRect().right);
    assert.ok(right <= 92, `Settings leaves ${right} px at ${width}`);
    await noOverflow(page, `Settings at ${width}`);
    await page.getByRole("button", { name: "About Filewirl", exact: true }).first().click();
    await page.locator(".about-hero").waitFor();
    await fills(".about-hero", "dialog.about-sheet");
    const [slot, button] = await Promise.all([page.locator(".about-update-slot").boundingBox(), page.locator(".about-update-slot").getByRole("button", { name: "Check for updates" }).boundingBox()]);
    assert.ok(Math.abs(slot.x + slot.width / 2 - button.x - button.width / 2) <= 1, `Check for updates is off centre at ${width}`);
    await context.close();
  }));
  // Most used follows how often tools are opened, lets old habits fade, and can be reset.
  {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" });
    await context.addInitScript(() => {
      window.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } }, transformCallback: () => 1, unregisterCallback: () => {}, invoke: async (command) => ({ selection: { files: [], smoke: false, checksum: false, host_settings: true }, app_version: "0.0.1", check_for_updates: { current: "0.0.1", newer: false, latest: null } })[command] ?? null };
      localStorage.setItem("filewirl-welcomed-v1", "yes");
      if (localStorage.getItem("seeded")) return;
      localStorage.setItem("seeded", "yes");
      const day = 86_400_000, now = Date.now();
      localStorage.setItem("filewirl-tool-uses", JSON.stringify({ ocr: { count: 12, score: 12, at: now - 200 * day }, "pdf-sign": { count: 2, score: 2, at: now }, "not-a-tool": { count: 99, score: 99, at: now }, resize: "damaged" }));
    });
    const page = await context.newPage();
    await page.goto(base);
    const region = page.getByRole("region", { name: "Most used", exact: true });
    const names = () => region.locator(".hm-bento strong").allTextContents();
    await region.waitFor();
    // Twelve uses 200 days ago weigh less than two today; unknown and damaged entries are dropped.
    assert.deepEqual((await names()).slice(0, 2), ["Sign and add to PDF", "Read text in scans"]);
    await region.getByText("Opened 2 times").waitFor();
    for (let i = 0; i < 3; i++) {
      await region.getByRole("button", { name: /^Merge PDFs/ }).click();
      await page.getByRole("heading", { name: "Merge PDFs", exact: true, level: 1 }).waitFor();
      await page.keyboard.press("Control+1");
      await region.waitFor();
    }
    assert.equal((await names())[0], "Merge PDFs");
    await page.reload();
    await region.waitFor();
    assert.equal((await names())[0], "Merge PDFs");
    assert.equal(new Set(await names()).size, 9, "a tool is shown twice");
    await page.getByRole("button", { name: "Settings", exact: true }).first().click();
    await page.locator(".pref-row").filter({ hasText: "Favourite and most used tools" }).getByRole("button", { name: "Reset" }).click();
    await page.getByRole("button", { name: "Forget", exact: true }).click();
    await page.keyboard.press("Control+1");
    await page.getByRole("region", { name: "Popular tools", exact: true }).waitFor();
    assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-tool-uses")), null);
    await context.close();
  }
  console.log("Home, search palette and mixed-selection contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
