// The screens of the newer tools: each is opened from search, used, and what it
// sends to the native side is compared with what the engine reads. The native
// side is doubled here. A second pass records every payload of every option into
// apps/studio/src-tauri/fixtures/ui-calls.json, which the Studio contract test
// (workspace/ui_contract.rs) sends through the real commands and engine. After
// an intended change: FILEWIRL_WRITE_CALLS=1 node scripts/check-new-tools.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile, stat, writeFile } from "node:fs/promises";
import { resolve, extname, sep, join } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { chooseOption, offeredOptions } from "./choose-option.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { settled, still } from "./ui-wait.mjs";
const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const shots = process.env.FILEWIRL_SHOTS;
const engine = process.env.FILEWIRL_TEST_BROWSER === "webkit" ? "webkit" : "chromium";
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
if (shots) await mkdir(shots, { recursive: true });

function doubles() {
  localStorage.setItem("filewirl-welcomed-v1", "yes");
  const canvas = document.createElement("canvas");
  canvas.width = 595;
  canvas.height = 842;
  const paint = canvas.getContext("2d");
  paint.fillStyle = "#fff";
  paint.fillRect(0, 0, 595, 842);
  paint.fillStyle = "#333";
  paint.font = "22px sans-serif";
  paint.fillText("Sample agreement", 60, 90);
  for (let i = 0; i < 18; i++) paint.fillRect(60, 130 + i * 28, 300 + ((i * 53) % 170), 8);
  const picture = canvas.toDataURL();
  const info = { pages: 3, version: "1.7", bytes: 360000, title: null, author: null, subject: null, keywords: null, creator: null, producer: null, xmp: false, outlines: true, forms: true, tagged: false, protected: false, links: false, chapters: [["Start", 1], ["End", 3]], sizes: Array.from({ length: 3 }, () => [595, 842, 0]) };
  const widget = (y, option = null) => ({ page: 1, rect: { x: 0.1, y, width: 0.4, height: 0.03 }, option });
  const field = (name, kind, extra) => ({ name, kind, value: null, options: [], read_only: false, required: false, multiline: false, editable: false, multi_select: false, max_length: null, widgets: [widget(0.2)], ...extra });
  window.__calls = [];
  window.__files = { format: "mp4", count: 1 };
  let kept = [];
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
    transformCallback: () => 1,
    unregisterCallback: () => {},
    convertFileSrc: (id, scheme) => `${scheme}://localhost/${id}`,
    invoke: async (command, args) => {
      if (/^(save_|run_|signature_save|signature_delete)/.test(command)) window.__calls.push({ command, args: JSON.parse(JSON.stringify(args)) });
      if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
      if (command === "pdf_selection") return [{ id: "p1", name: "agreement.pdf", info }, ...(localStorage.getItem("two-pdfs") ? [{ id: "p2", name: "appendix.pdf", info }] : [])];
      if (command === "choose_output_directory") return { id: "d1", name: "Out" };
      if (command === "pdf_pages") return args.pages.map((page) => ({ page, width: 595, height: 842, picture }));
      if (command === "pdf_edit_info") return { pages: info.sizes.map(() => ({ width: 595, height: 842, rotate: 0 })), digitally_signed: true, protected: false, xfa: window.__xfa ?? "none", fields: window.__xfa === "only" ? [] : [field("Full name", "text", { required: true }), field("I agree", "checkbox", { value: false, widgets: [widget(0.3)] }), field("Plan", "radio", { options: ["basic", "pro"], widgets: [widget(0.4, "basic")] }), field("Country", "combo", { options: ["India", "Kenya"] }), field("Topics", "list", { options: ["a", "b"], multi_select: true })] };
      if (command === "signature_list") return kept;
      if (command === "signature_save") return (kept = [...kept, { id: "s1", kind: args.kind, data: args.data }]);
      if (command === "signature_delete") return (kept = []);
      const saved = { id: "o1", name: "agreement-copy.pdf", pages: 3, files: 1, bytes: 120000, source_bytes: 360000, images: 0, directory: false, protected: false, notes: ["1 attachment was not carried over."] };
      if (command === "save_pdf_edit") return { saved, warnings: ["This PDF has a digital signature. The saved copy changes the document, so that signature will no longer verify."] };
      if (command === "save_pdf") return saved;
      if (command === "choose_documents") {
        const { format, count } = window.__files;
        const family = (f) => (["mp4", "mkv", "mov", "webm"].includes(f) ? "video" : ["mp3", "wav", "m4a"].includes(f) ? "audio" : "document");
        const formats = [format, ...(window.__files.more ?? Array(count - 1).fill(format))];
        return { files: formats.map((f, i) => ({ id: `f${i}`, name: `clip-${i}.${f}`, report: { family: family(f), format: f, bytes: 4_000_000, details: window.__film?.[f] ?? [], items: [] } })), rejected: [] };
      }
      if (command === "clear_documents" || command === "clear_pdfs") return null;
      if (["file_selection", "utility_selection"].includes(command)) return [];
      if (command === "history_list") return { enabled: false, retention_days: 30, available: true, entries: [] };
      if (command === "audio_outputs") return ["wav", "flac", "mp3", "opus", "m4a"];
      if (command === "video_outputs") return ["mp4", "mov", "webm", "mkv", "gif"];
      if (command === "system_video_outputs") return window.__system ?? [];
      if (command === "video_codecs") return ["hevc", "prores"];
      if (command === "media_preview") return { seconds: 90, details: [["Duration", "01:30"]], frame: null, peaks: [10, 200, 90] };
      if (command === "run_file_tool") return { outputs: [{ id: "o2", name: "result", bytes: 1000, directory: false }], source_bytes: 4_000_000, notices: [] };
      return null;
    },
  };
}

// Every payload of the newer actions and settings, one entry per option set.
async function payloads() {
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, locale: "en-US", timezoneId: "UTC", reducedMotion: "reduce" });
  await context.addInitScript(() => localStorage.setItem("two-pdfs", "yes"));
  await context.addInitScript(doubles);
  const page = await context.newPage();
  await page.clock.setFixedTime(new Date("2026-01-15T12:00:00Z"));
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  const recorded = [];
  const settings = () => page.locator(":is(.pdf-settings, .tw-settings):visible");
  const open = async (title) => {
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(title);
    await page.keyboard.press("Enter");
    await page.locator("dialog.command-palette[open]").waitFor({ state: "detached" });
    await page.getByRole("heading", { level: 1, name: title }).waitFor();
    const reset = settings().getByRole("button", { name: "Reset", exact: true });
    if ((await reset.count()) === 1 && (await reset.isEnabled())) await reset.click();
  };
  const radio = (group, label) => page.getByRole("radiogroup", { name: group }).locator("label", { hasText: label }).first().click();
  const box = (label) => settings().getByLabel(label, { exact: true });
  const toggle = (name) => settings().getByRole("switch", { name });
  const button = (name) => settings().getByRole("button", { name, exact: true });
  const count = () => page.evaluate(() => window.__calls.length);
  // Presses the run button and records the call it makes.
  const run = async (name, command, confirm, files) => {
    const before = await count();
    const action = page.locator(".tool-action-bar:visible button.primary");
    if (await action.count()) await action.click();
    else await page.locator(".pdf-tool-view:visible .tool-action-bar button.primary").click();
    if (confirm) await page.getByRole("button", { name: confirm, exact: true }).click();
    await page.waitForFunction(([n, c]) => window.__calls.length > n && window.__calls.at(-1)?.command === c, [before, command]);
    const call = await page.evaluate(() => window.__calls.at(-1));
    // Another tool opens once this one is done.
    await page.waitForFunction(() => !document.querySelector(".tool-action-bar.is-busy"));
    recorded.push({ name, ...call, ...(files && { files }) });
    await page.waitForFunction(() => ![...document.querySelectorAll("button.run, .tool-action-bar button.primary")].some((b) => b.offsetParent && b.textContent.includes("Working")));
    // A finished run shows its result; the settings come back with "Change settings and run again".
    const again = page.getByRole("button", { name: "Change settings and run again" });
    if (await again.count()) await again.click();
  };
  const took = async (name, work) => {
    const before = await count();
    await work();
    await page.waitForFunction((n) => window.__calls.length > n, before);
    recorded.push({ name, ...(await page.evaluate(() => window.__calls.at(-1))) });
    // Another tool opens once this one is done.
    await page.waitForFunction(() => !document.querySelector(".tool-action-bar.is-busy, .command-palette [aria-disabled=true]"));
  };
  const picture = Buffer.from(
    (await page.evaluate(() => { const c = document.createElement("canvas"); c.width = 120; c.height = 60; const x = c.getContext("2d"); x.fillStyle = "#fff"; x.fillRect(0, 0, 120, 60); x.fillStyle = "#c00"; x.fillRect(10, 10, 100, 40); return c.toDataURL(); })).split(",")[1],
    "base64",
  );
  const logo = { name: "logo.png", mimeType: "image/png", buffer: picture };
  // A tool keeps Advanced as it was left, so it is only opened when it is closed.
  const advanced = async () => { const part = settings().locator("summary", { hasText: "Advanced" }); if (!(await part.evaluate((s) => s.parentElement.open))) await part.click(); };

  // Sign and add: every kind of mark, drawn, typed and uploaded signatures.
  const signEditor = () => open("Sign and add to PDF");
  const clearMarks = () => button("Reset").click();
  await signEditor();
  await button("Signature").click();
  const pad = settings().locator("canvas");
  await pad.scrollIntoViewIfNeeded();
  const at = await pad.boundingBox();
  await page.mouse.move(at.x + 20, at.y + 20);
  await page.mouse.down();
  await page.mouse.move(at.x + 150, at.y + 50, { steps: 5 });
  await page.mouse.up();
  await button("Add to page").click();
  await page.getByRole("button", { name: /^Signature on page 1/ }).waitFor();
  await took("signature_save drawn", () => settings().getByRole("button", { name: /Save this signature/ }).click());
  await run("place: drawn signature", "save_pdf_edit");
  await took("signature_delete", async () => {
    await button("Signature").click();
    await button("Delete saved signature 1").click();
    await page.getByRole("dialog").getByRole("button", { name: "Delete", exact: true }).click();
  });
  await clearMarks();
  await button("Initials").click();
  await radio("Make initials", "Type");
  await box("Your initials").fill("AL");
  await button("Add to page").click();
  await page.getByRole("button", { name: /^Initials on page 1/ }).waitFor();
  await toggle("Recolour with one ink").check();
  await toggle("Remove white background").check();
  await radio("Apply to", "Range");
  await box("Pages").fill("2-3");
  await took("signature_save initials", () => settings().getByRole("button", { name: /Save this initials/ }).click());
  await run("place: recoloured initials on a range", "save_pdf_edit");
  await clearMarks();
  await button("Signature").click();
  await radio("Make a signature", "Upload");
  await settings().locator('.signature-pad input[type="file"]').setInputFiles(logo);
  await page.getByRole("button", { name: /^Signature on page 1/ }).waitFor();
  await run("place: uploaded signature", "save_pdf_edit");
  await clearMarks();
  await button("Picture").click();
  await settings().locator('input[type="file"]').setInputFiles(logo);
  await page.getByRole("button", { name: /^Picture on page 1/ }).waitFor();
  await run("place: picture", "save_pdf_edit");
  await clearMarks();
  for (const style of ["Long", "Short", "2026-01-31"]) {
    await button("Date").click();
    await radio("Date style", style);
  }
  await button("Text").click();
  await box("Text").fill("Approved");
  await box("Text size").fill("14");
  await settings().getByLabel("Opacity, exact value").fill("60");
  await run("place: dates and sized text", "save_pdf_edit");
  await clearMarks();
  for (const kind of ["Line", "Arrow", "Ellipse"]) {
    await button(kind).click();
    await button("Add in the middle of the page").click();
  }
  await button("Pen").click();
  const sheet = await page.locator(".pdf-editor-board .stage-paper").boundingBox();
  await page.mouse.move(sheet.x + 40, sheet.y + 60);
  await page.mouse.down();
  await page.mouse.move(sheet.x + 90, sheet.y + 80, { steps: 1 });
  await page.mouse.up();
  await button("Text").click();
  await box("Text").fill("Approved by\nAda");
  await radio("Alignment", "Centre");
  await toggle("Bold").check();
  await toggle("Italic").check();
  await settings().getByRole("spinbutton", { name: "Turn" }).fill("30");
  await run("place: shapes, pen and turned lines of text", "save_pdf_edit");
  await clearMarks();
  for (const kind of ["Highlight", "Underline", "Strike out", "Rectangle"]) {
    await button(kind).click();
    await button("Add in the middle of the page").click();
  }
  await button("Note").click();
  await box("Note").fill("Please check");
  await run("place: annotations", "save_pdf_edit");
  // Marks of one size go beside each other, not on top.
  const placed = recorded.at(-1).args.request.action.items.map((m) => m.rects?.[0] ?? m.rect ?? m).map(({ x, y }) => `${x},${y}`);
  assert.equal(new Set(placed).size, placed.length, `marks lie on top of each other: ${placed.join(" ")}`);
  await radio("Save to", "A folder you choose");
  await button("Choose output folder").click();
  await button("Change Out").waitFor(); // the answer moves what is under it
  await advanced();
  await box("File name").fill("signed copy");
  await toggle("Protect the copy with a password").check();
  await box("Password").fill("open-me");
  await box("Confirm").fill("open-me");
  await run("place: folder, name and password", "save_pdf_edit");

  // Fill a form.
  await open("Fill PDF form");
  await box("Full name (required)").fill("Grace");
  await toggle("I agree").check();
  await settings().getByLabel("Plan").selectOption("pro");
  await settings().getByLabel("Country").selectOption("Kenya");
  await settings().getByRole("checkbox", { name: "a", exact: true }).check();
  await settings().getByRole("checkbox", { name: "b", exact: true }).check();
  await run("fill_form: every kind", "save_pdf_edit");
  await toggle("Flatten the form").check();
  await run("fill_form: flattened", "save_pdf_edit");

  // Redact.
  await open("Redact PDF");
  await button("Add an area to this page").click();
  await run("redact: one page", "save_pdf_edit", "Redact and save");
  await radio("Repeat area on", "Range");
  await box("Pages").fill("1, 3");
  await radio("Redrawn page quality", "150 ppi");
  await box("Box colour, HEX").fill("#aa0000");
  await toggle("Turn every page into a picture").check();
  await run("redact: range, 150 ppi, colour, every page", "save_pdf_edit", "Redact and save");
  await radio("Redrawn page quality", "300 ppi");
  await run("redact: 300 ppi", "save_pdf_edit", "Redact and save");

  // Image watermark: each position, then the other settings.
  await open("Image watermark on PDF");
  await settings().locator('input[type="file"]').setInputFiles(logo);
  await page.locator(".pdf-editor-board .mark-picture").waitFor();
  for (const position of ["Top left", "Top centre", "Top right", "Middle left", "Centre", "Middle right", "Bottom left", "Bottom centre", "Bottom right"]) {
    await settings().getByRole("radio", { name: position, exact: true }).click();
    await run(`image_watermark: ${position}`, "save_pdf_edit");
  }
  await settings().getByLabel("Width, exact value").fill("100");
  await settings().getByLabel("Opacity, exact value").fill("100");
  await toggle("Remove white background").check();
  await radio("Pages", "Choose pages");
  await box("Range").fill("2");
  await run("image_watermark: full width, range, no white", "save_pdf_edit");

  // Resize: each paper, orientation and fit.
  await open("Resize PDF pages");
  for (const paper of ["A4", "US Letter", "A3", "A5", "US Legal", "Tabloid"]) {
    await settings().getByRole("combobox", { name: "Paper" }).click();
    await page.getByRole("option", { name: paper, exact: true }).click();
    await run(`resize: ${paper}`, "save_pdf_edit");
  }
  for (const orientation of ["Portrait", "Landscape"]) {
    await radio("Orientation", orientation);
    await run(`resize: ${orientation}`, "save_pdf_edit");
  }
  await radio("Content", "Fill paper");
  await radio("Pages", "Choose pages");
  await box("Range").fill("1-2");
  await run("resize: fill, range", "save_pdf_edit");
  await settings().getByRole("combobox", { name: "Paper" }).click();
  await page.getByRole("option", { name: /Custom size/ }).click();
  await box("Width").fill("100");
  await box("Height").fill("150");
  await run("resize: custom", "save_pdf_edit");

  // Headers and footers.
  await open("Headers and footers");
  await box("Footer centre").fill("Page {n} of {total}");
  await run("header_footer: footer only", "save_pdf");
  for (const [label, text] of [["Header left", "{file}"], ["Header centre", "Draft"], ["Header right", "{date}"], ["Footer left", "Left"], ["Footer right", "{n}"]]) await box(label).fill(text);
  await box("Date").fill("January 2026");
  await settings().getByLabel("Size, exact value").fill("14");
  await settings().getByLabel("Distance from edge, exact value").fill("40");
  await box("Colour, HEX").fill("#336699");
  await toggle("Leave the first page bare").check();
  await radio("Pages with text", "Choose pages");
  await box("Pages").fill("2-3");
  await run("header_footer: every setting", "save_pdf");
  // Reset replaces a colour that is still being typed.
  await box("Colour, HEX").fill("#12");
  await button("Reset").click();
  await page.waitForFunction((e) => /^#[0-9a-f]{6}$/i.test(e.value) && e.value !== "#336699", await box("Colour, HEX").elementHandle(), { timeout: 5000 });

  // Bookmarks, on and off, for each tool that offers them.
  for (const title of ["Merge PDFs", "Split PDF", "Organise PDF pages", "Extract PDF pages"]) {
    await open(title);
    // The summary counts the pages of every file being merged.
    if (title === "Merge PDFs") await page.locator(".tool-action-bar:visible").getByText("6 pages in the result").waitFor({ timeout: 3000 });
    if (title === "Extract PDF pages") await page.getByRole("button", { name: /^Page 1: / }).click();
    await run(`${title}: keeps bookmarks`, "save_pdf");
    if (title === "Merge PDFs") {
      await toggle("Add a bookmark for each file").check();
      await run(`${title}: a bookmark per file`, "save_pdf");
    }
    await toggle("Keep bookmarks").uncheck();
    await run(`${title}: without bookmarks`, "save_pdf");
  }

  // Other ways to split, blank pages, repeated watermarks and Bates numbers.
  await open("Split PDF");
  await settings().getByRole("radio", { name: "Bookmarks", exact: true }).check();
  await run("Split PDF: at bookmarks", "save_pdf");
  await settings().getByRole("radio", { name: "File size", exact: true }).check();
  await box("Largest file").fill("0.4");
  await run("Split PDF: by file size", "save_pdf");
  await open("Organise PDF pages");
  await page.getByRole("button", { name: /^Page 2: / }).first().click();
  await page.getByRole("button", { name: "Insert blank page" }).click();
  await run("Organise PDF pages: with a blank page", "save_pdf");
  await open("Watermark PDF");
  await toggle("Repeat over the page").check();
  await settings().getByRole("radio", { name: "Angle", exact: true }).check();
  await settings().getByRole("slider", { name: "Angle" }).fill("30");
  await settings().getByRole("radio", { name: "Under the page" }).check();
  await run("Watermark PDF: repeated, turned, under the page", "save_pdf");
  await open("Add page numbers");
  await chooseOption(settings().getByRole("combobox", { name: "Style", exact: true }), "bates");
  await box("Before the number").fill("ACME-");
  await box("Start at").fill("120");
  await run("Add page numbers: Bates", "save_pdf");

  // Owner password and permissions.
  await open("Protect PDF");
  const protect = async (name) => {
    await box("Password").fill("open-me");
    await box("Confirm").fill("open-me");
    await run(name, "save_pdf");
  };
  await advanced();
  await box("Owner password").fill("owner-only");
  await protect("protect: owner password");
  await box("Owner password").fill("owner-only");
  await toggle("Allow printing").uncheck();
  await toggle("Allow copying text and pictures").uncheck();
  await toggle("Allow editing").check();
  await protect("protect: owner password and permissions");

  // File tools.
  const files = () => page.locator(".tw-settings:visible");
  const choose = async (title, wanted) => {
    await open(title);
    await page.evaluate((w) => (window.__files = w), wanted);
    const clear = page.getByRole("button", { name: "Clear all files" }), pick = page.getByRole("button", { name: /^(Choose files|Use a list of lines( instead)?)$/ });
    const confirm = page.getByRole("button", { name: "Discard and clear" });
    // Files of the tool before may still be on their way here.
    await settled(async () => `${await clear.count()} ${await pick.count()}`, 300);
    if (await clear.count()) {
      await clear.click();
      await confirm.or(pick).first().waitFor();
      if (await confirm.count()) await confirm.click();
    }
    await pick.click();
    await page.locator(".tool-action-bar:visible button.primary").waitFor();
    // Once the file is read the settings move up; a list opened before then closes.
    await still(async () => files().first().locator("label, [role=combobox]").last().boundingBox().catch(() => null));
  };
  let chosen;
  const pick = async (title, ...formats) => {
    chosen = formats;
    await choose(title, { format: formats[0], count: formats.length, more: formats.slice(1) });
  };
  const save = (name) => run(name, "run_file_tool", null, chosen);
  const more = async () => {
    const summary = files().locator("summary", { hasText: "Advanced" });
    if ((await summary.count()) && !(await summary.evaluate((s) => s.parentElement.open))) await summary.click();
  };

  await pick("Remove media metadata", "mp3");
  await save("media-strip: everything");
  await more();
  await toggle("Keep title and artist").check();
  await save("media-strip: keeps title and artist");
  await toggle("Keep cover picture").check();
  await save("media-strip: keeps title, artist and cover");

  await pick("Add audio to video", "mp4", "mp3");
  await save("video-add-audio: replace");
  await radio("Video's own sound", "Mix with it");
  await more();
  await files().getByLabel("Added audio volume, exact value").fill("-6");
  await files().getByLabel("Original volume, exact value").fill("-3");
  await files().getByLabel("Start the audio at", { exact: true }).fill("0.5");
  await toggle("Repeat until the video ends").check();
  await save("video-add-audio: mix with gains, offset and loop");
  await files().getByLabel("Start the audio at", { exact: true }).fill("-0.5");
  await save("video-add-audio: skips into the audio");

  // Only files that can hold the film's picture as it is are offered.
  await page.evaluate(() => { window.__film = { mp4: [["Video", "960 × 540 · H264"], ["Audio", "AAC · 48000 Hz · mono"]], webm: [["Video", "960 × 540 · VP8"], ["Audio", "AAC · 48000 Hz"]] }; });
  await pick("Add audio to video", "mp4", "mp3");
  assert.deepEqual((await offeredOptions(files().getByLabel("Save as"))).sort(), ["mkv", "mov", "mp4"]);
  await pick("Add audio to video", "webm", "mp3");
  assert.deepEqual((await offeredOptions(files().getByLabel("Save as"))).sort(), ["mkv", "webm"]);
  await pick("Add subtitles to video", "webm", "srt");
  assert.deepEqual(await offeredOptions(files().getByLabel("Save as")), ["mkv"], "WebM holds no AAC sound");
  await page.evaluate(() => { window.__film = undefined; });

  await pick("Compress PDF to a size", "pdf");
  for (const limit of ["100 KB", "200 KB", "500 KB", "1 MB", "2 MB"]) {
    await radio("Common limits", limit);
    await save(`pdf-target-size: ${limit}`);
  }
  await more();
  await files().getByLabel("Lowest picture quality, exact value").fill("60");
  await files().getByRole("spinbutton", { name: /Maximum size/ }).fill("750");
  await save("pdf-target-size: custom size and quality");

  for (const [title, ...formats] of [["Convert audio", "wav"], ["Join audio", "wav", "wav"], ["Video to audio", "mp4"]]) {
    await pick(title, ...formats);
    await more();
    for (const target of ["-14", "-16", "-23"]) {
      await radio("Loudness target", target);
      await save(`${title}: loudness ${target}`);
    }
    await radio("Loudness target", "Custom");
    await files().getByLabel("Loudness", { exact: true }).fill("-20");
    await save(`${title}: custom loudness`);
  }

  // Speed is recorded for both a format every engine writes and MP4, which
  // some computers leave to the system converter.
  for (const format of ["mp4", "webm"]) {
    await pick("Convert video", format);
    await chooseOption(files().getByLabel("Save as"), format);
    for (const speed of ["0.5×", "0.75×", "1.25×", "1.5×", "2×"]) {
      await more();
      await radio("Speed", speed);
      await save(`video-convert: ${format} at ${speed}`);
    }
  }
  await pick("Convert video", "webm");
  await chooseOption(files().getByLabel("Save as"), "webm");
  await more();
  await files().getByRole("switch", { name: "Crop the picture" }).check();
  for (const [side, px] of [["Top", 8], ["Bottom", 16], ["Left", 32], ["Right", 24]]) await files().getByRole("spinbutton", { name: side, exact: true }).fill(String(px));
  await save("video-convert: cropped");
  await pick("Convert video", "webm");
  await chooseOption(files().getByLabel("Save as"), "webm");
  await files().getByRole("radio", { name: /Target size/ }).check();
  await files().getByRole("spinbutton", { name: /Largest size/ }).fill("0.2");
  await save("video-convert: under 200 KB");
  for (const [title, tool, format, saveAs] of [["Split audio", "audio-split", "wav", "wav"], ["Split video", "video-split", "webm", "webm"]]) {
    await pick(title, format);
    await chooseOption(files().getByLabel("Save as"), saveAs);
    await files().getByLabel("Length of each part", { exact: true }).fill("1");
    await save(`${tool}: every second`);
    await radio("Split by", "Equal parts");
    await files().getByRole("spinbutton", { name: /Number of parts/ }).fill("4");
    await save(`${tool}: four equal parts`);
    await radio("Split by", "Split points");
    for (const time of ["1.25", "0:00.5"]) {
      await files().getByLabel("Add a split point", { exact: true }).fill(time);
      await files().getByRole("button", { name: "Add", exact: true }).click();
    }
    await save(`${tool}: at chosen times`);
  }
  await pick("Crop PDF", "pdf");
  for (const [side, mm] of [["Top", 10], ["Bottom", 20], ["Left", 15], ["Right", 5]]) await files().getByRole("spinbutton", { name: side, exact: true }).fill(String(mm));
  await save("pdf-crop: every side");
  // Barcodes: typed text and a list, subtitles and PDF repair.
  await open("Make barcodes");
  const typed = page.locator(".tw:visible");
  await typed.getByLabel("Text or number").fill("400638133393");
  await chooseOption(typed.getByLabel("Barcode type"), "ean13");
  await took("barcode-create: typed EAN-13", () => typed.getByRole("button", { name: "Choose a folder and save" }).click());
  await pick("Make barcodes", "txt");
  await chooseOption(files().getByLabel("Barcode type"), "ean13");
  await files().getByRole("switch", { name: "Print the text below" }).uncheck();
  await save("barcode-create: a list without printed text");
  await pick("Read barcodes", "png");
  await save("barcode-read: text");

  await pick("Convert subtitles", "srt");
  await chooseOption(files().getByLabel("Save as"), "vtt");
  await files().getByLabel("Move the times by", { exact: true }).fill("1.5");
  await save("subtitle-convert: to VTT, shifted");
  await pick("Extract subtitles", "mkv");
  await save("subtitle-extract: SRT");
  await pick("Add subtitles to video", "webm", "srt");
  await files().getByLabel("Language", { exact: true }).fill("eng");
  await save("subtitle-add: with a language");

  await pick("Read text in scans", "png");
  await save("ocr: a searchable PDF");
  await pick("Read text in scans", "png");
  await chooseOption(files().getByLabel("Save as"), "txt");
  await save("ocr: text");

  await pick("Pages per sheet", "pdf");
  await files().getByRole("radio", { name: "4", exact: true }).click();
  await files().getByRole("radio", { name: "Letter", exact: true }).click();
  await files().getByRole("switch", { name: "Line round each page" }).check();
  await save("pdf-sheets: four pages with lines");
  await pick("Pages per sheet", "pdf");
  await files().getByRole("radio", { name: "Booklet" }).click();
  await save("pdf-sheets: a booklet");

  await pick("Repair PDF", "pdf");
  await save("pdf-repair");

  // Where the system converter writes MP4, the picture can still be edited, but
  // the converter has no quality or target size to set.
  await page.evaluate(() => (window.__system = ["mp4"]));
  await page.reload();
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  await page.evaluate(() => (window.__system = ["mp4"]));
  await pick("Convert video", "mp4");
  assert.equal(await page.getByRole("radiogroup", { name: "Speed" }).count(), 1);
  assert.equal(await page.getByText("Target size", { exact: true }).count(), 0);

  assert.deepEqual(errors, []);
  await context.close();

  // Pictures differ from one browser to another and dragged boxes by a pixel,
  // so pictures are stored as a marker, box numbers are not compared and pen
  // strokes are compared to a hundredth of the page.
  const stored = JSON.parse(JSON.stringify(recorded, (key, value) => (typeof value === "string" && /^iVBOR/.test(value) ? "<png>" : value)));
  const shape = (value) => JSON.stringify(value, (key, v) => {
    if (key === "strokes") return v.map((stroke) => stroke.map((point) => point.map((n) => n.toFixed(2))));
    return ["x", "y", "width", "height"].includes(key) && typeof v === "number" ? "n" : v;
  });
  const fixture = resolve(root, "apps/studio/src-tauri/fixtures/ui-calls.json");
  if (process.env.FILEWIRL_WRITE_CALLS) await writeFile(fixture, "[\n" + stored.map((c) => JSON.stringify(c)).join(",\n") + "\n]\n");
  const kept = JSON.parse(await readFile(fixture, "utf8"));
  assert.deepEqual(stored.map(shape), kept.map(shape), "the screens send something new: rerun with FILEWIRL_WRITE_CALLS=1, then run the Studio contract test");
}

let browser;
const problems = [];
try {
  browser = await { chromium, webkit }[engine].launch({ headless: true });
  // The 390px variant is covered by check-tool-screens (settings are a drawer there); the payload assertions run docked.
  for (const [width, theme] of [[1280, "light"], [1280, "dark"]]) {
    const context = await browser.newContext({ viewport: { width, height: 900 }, colorScheme: theme, reducedMotion: "reduce" });
    await context.addInitScript(doubles);
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    const settings = () => page.locator(".pdf-settings:visible");
    // Below 981px the settings are a drawer: open it to reach them, close it to reach the footer.
    const narrow = width < 981;
    const isOpen = () => page.evaluate(() => { const el = document.querySelector(".pdf-settings, .tw-settings"); if (!el) return false; const r = el.getBoundingClientRect(); return r.width > 0 && r.left < innerWidth - 10 && getComputedStyle(el).visibility !== "hidden"; });
    const drawerOpen = async () => { const b = page.locator(".tw-settings-open:visible"); if (narrow && (await b.count()) && !(await isOpen())) await b.click(); };
    const run = () => {
      const loc = page.locator(".pdf-tool-view:visible .tool-action-bar button.primary");
      if (!narrow) return loc;
      const click = loc.click.bind(loc);
      loc.click = async (...a) => { if (await isOpen()) await page.keyboard.press("Escape"); await click(...a); await drawerOpen(); };
      return loc;
    };
    const open = async (title) => {
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(title);
      await page.keyboard.press("Enter");
      await page.locator("dialog.command-palette[open]").waitFor({ state: "detached" });
    await page.getByRole("heading", { level: 1, name: title }).waitFor();
      // The PDF of this session is open already. The start screen shows until the
      // engine has said so, and then goes: nothing on it is there to be pressed.
      await drawerOpen();
    };
    const last = () => page.evaluate(() => window.__calls.at(-1));
    const check = async (name) => {
      await page.waitForTimeout(150);
      if (await page.evaluate(() => document.documentElement.scrollWidth > innerWidth + 1)) problems.push(`${name} ${width} ${theme}: scrolls sideways`);
      const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
      for (const v of found) problems.push(`${name} ${width} ${theme}: ${v.id} ${v.nodes.slice(0, 3).map((n) => n.target).join(" ")}`);
      if (shots) await page.screenshot({ path: join(shots, `${engine}-${width}-${theme}-${name}.png`), fullPage: true });
    };
    const radio = (group, label) => page.getByRole("radiogroup", { name: group }).locator("label", { hasText: label }).first().click();

    // Sign and add.
    await open("Sign and add to PDF");
    await settings().getByText("not a certificate (digital) signature").waitFor();
    await settings().getByText("has a digital signature").waitFor();
    await settings().getByRole("button", { name: "Signature", exact: true }).click();
    await radio("Make a signature", "Type");
    await settings().getByLabel("Your name").fill("Ada Lovelace");
    await settings().getByRole("button", { name: "Add to page" }).click();
    await page.getByRole("button", { name: /^Signature on page 1/ }).waitFor();
    await page.getByRole("button", { name: /^Signature on page 1/ }).press("ArrowLeft");
    await radio("Apply to", "All pages");
    assert.equal(await page.evaluate(() => window.__calls.filter((c) => c.command === "signature_save").length), 0, "nothing is kept unasked");
    await settings().getByRole("button", { name: /Save this signature/ }).click();
    await page.waitForFunction(() => window.__calls.at(-1)?.args?.kind === "signature");
    await settings().getByRole("button", { name: "Date", exact: true }).click();
    await settings().getByRole("button", { name: "Duplicate" }).click();
    await settings().getByRole("button", { name: "Delete", exact: true }).click();
    await settings().getByRole("button", { name: "Highlight" }).click();
    const paper = page.locator(".pdf-editor-board .stage-paper");
    if (narrow && (await isOpen())) await page.keyboard.press("Escape");
    await paper.scrollIntoViewIfNeeded();
    const box = await paper.boundingBox();
    await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.6, box.y + box.height * 0.32, { steps: 4 });
    await page.mouse.up();
    await drawerOpen();
    await check("sign");
    await run().click();
    await settings().getByRole("button", { name: "Open PDF" }).waitFor();
    let sent = (await last()).args.request;
    assert.equal(sent.document, "p1");
    assert.equal(sent.pictures.length, 1);
    assert.deepEqual(sent.action.items.map((i) => i.kind), ["image", "image", "image", "text", "highlight"]);
    assert.deepEqual(sent.action.items.slice(0, 3).map((i) => i.page), [1, 2, 3]);
    assert.ok(Math.abs(sent.action.items[4].rects[0].width - 0.4) < 0.02);
    assert.equal(sent.protect, null);

    // Fill a form.
    await open("Fill PDF form");
    await settings().getByLabel("Full name (required)").fill("Grace");
    await settings().getByRole("switch", { name: "I agree" }).check();
    await settings().getByLabel("Plan").selectOption("pro");
    await settings().getByRole("checkbox", { name: "b" }).check();
    await settings().getByRole("switch", { name: "Flatten the form" }).check();
    await check("fill");
    await run().click();
    await settings().getByRole("button", { name: "Open PDF" }).waitFor();
    sent = (await last()).args.request;
    assert.deepEqual(sent.action, { kind: "fill_form", values: { "Full name": "Grace", "I agree": true, Plan: "pro", Topics: ["b"] }, flatten: true });

    // Redact, repeated across pages, confirmed first.
    await open("Redact PDF");
    await settings().getByText("redrawn as pictures").waitFor();
    assert.ok(await run().isDisabled());
    await settings().getByRole("button", { name: "Add an area to this page" }).click();
    await radio("Repeat area on", "All pages");
    await check("redact");
    await run().click();
    await page.getByRole("button", { name: "Redact and save", exact: true }).click();
    await settings().getByRole("button", { name: "Open PDF" }).waitFor();
    sent = (await last()).args.request;
    assert.deepEqual(sent.action.areas.map((a) => a.page), [1, 2, 3]);
    assert.equal(sent.action.dpi, 200);
    assert.equal(sent.action.every_page, false);

    // Image watermark.
    await open("Image watermark on PDF");
    const png = Buffer.from((await page.evaluate(() => { const c = document.createElement("canvas"); c.width = 120; c.height = 60; const x = c.getContext("2d"); x.fillStyle = "#c00"; x.fillRect(10, 10, 100, 40); return c.toDataURL(); })).split(",")[1], "base64");
    await settings().locator('input[type="file"]').setInputFiles({ name: "logo.png", mimeType: "image/png", buffer: png });
    await page.locator(".pdf-editor-board .mark-picture").waitFor();
    await check("image-watermark");
    await run().click();
    await settings().getByRole("button", { name: "Open PDF" }).waitFor();
    sent = (await last()).args.request;
    assert.equal(sent.action.kind, "image_watermark");
    assert.deepEqual([sent.action.scale, sent.action.opacity, sent.action.position, sent.pictures.length], [0.5, 0.25, "center", 1]);

    // Resize.
    await open("Resize PDF pages");
    await radio("Content", "Fill paper");
    await check("resize");
    await run().click();
    await settings().getByRole("button", { name: "Open PDF" }).waitFor();
    sent = (await last()).args.request;
    assert.deepEqual(sent.action, { kind: "resize", size: "a4", orientation: "auto", fit: "fill", pages: [] });

    // An XFA-only form is refused with a reason.
    await page.evaluate(() => (window.__xfa = "only"));
    await settings().getByRole("button", { name: "Change settings and run again" }).click();
    await settings().getByRole("button", { name: "Reset" }).click();
    await settings().getByText("This is an XFA form").waitFor();
    assert.ok(await run().isDisabled());
    await page.evaluate(() => (window.__xfa = "none"));

    // Headers and footers, bookmarks and the notes, owner password.
    await open("Headers and footers");
    await settings().getByLabel("Header left").fill("{file}");
    await settings().getByLabel("Footer centre").fill("Page {n} of {total}");
    await check("header-footer");
    await run().click();
    await settings().getByText("1 attachment was not carried over.").waitFor();
    sent = (await last()).args.request;
    assert.equal(sent.options.stamp.header_footer.footer.center, "Page {n} of {total}");
    assert.equal(sent.options.stamp.header_footer.margin, 28);
    await open("Split PDF");
    await settings().getByRole("switch", { name: "Keep bookmarks" }).uncheck();
    await run().click();
    await settings().getByText("1 attachment was not carried over.").waitFor();
    assert.equal((await last()).args.request.options.bookmarks, false);
    await check("split");
    await open("Protect PDF");
    await settings().getByLabel("Password", { exact: true }).fill("open-me");
    await settings().getByLabel("Confirm").fill("open-me");
    await settings().getByText("Advanced").click();
    await settings().getByLabel("Owner password").fill("owner-only");
    await run().click();
    await settings().getByRole("button", { name: "Open PDF" }).waitFor();
    assert.equal((await last()).args.request.options.protect.owner_password, "owner-only");

    // File tools.
    const files = () => page.locator(".tw-settings:visible");
    const choose = async (title, wanted) => {
      await open(title);
      await page.evaluate((w) => (window.__files = w), wanted);
      const clear = page.getByRole("button", { name: "Clear all files" }), pick = page.getByRole("button", { name: "Choose files" });
      const confirm = page.getByRole("button", { name: "Discard and clear" });
      // Files of the tool before may still be on their way here.
      await settled(async () => `${await clear.count()} ${await pick.count()}`, 300);
      if (await clear.count()) {
        await clear.click();
        await confirm.or(pick).first().waitFor();
        if (await confirm.count()) await confirm.click();
      }
      await pick.click();
    };
    const save = async () => {
      // The job this click asks for, not the one before it.
      const before = await page.evaluate(() => window.__calls.length);
      await page.locator(".tool-action-bar:visible button.primary").click();
      const job = await page.waitForFunction((n) => window.__calls.slice(n).find((c) => c.command === "run_file_tool" && !c.args.options.preview), before);
      const { args } = await job.jsonValue();
      // Another tool opens once this one is done.
      await page.waitForFunction(() => !document.querySelector(".tool-action-bar.is-busy"));
      return args;
    };

    await choose("Remove media metadata", { format: "mp4", count: 1 });
    await files().getByRole("switch", { name: "Keep title and artist" }).check();
    await check("media-strip");
    let call = await save();
    assert.equal(call.tool, "media-strip");
    assert.deepEqual(call.options, { keep_title_artist: true, keep_cover: false });

    // The video goes first however the two were chosen.
    await choose("Add audio to video", { format: "mp3", count: 2, more: ["mp4"] });
    await radio("Video's own sound", "Mix with it");
    await files().getByRole("switch", { name: "Repeat until the video ends" }).check();
    await check("video-add-audio");
    call = await save();
    assert.deepEqual(call.ids, ["f1", "f0"]);
    assert.deepEqual([call.options.audio_mode, call.options.loop_audio, call.options.to], ["mix", true, "mp4"]);

    await choose("Compress PDF to a size", { format: "pdf", count: 1 });
    await radio("Common limits", "500 KB");
    await check("pdf-target-size");
    call = await save();
    assert.deepEqual(call.options, { target_bytes: 500000, min_quality: 30 });

    await choose("Convert audio", { format: "wav", count: 1 });
    await radio("Loudness target", "-16");
    await check("loudness");
    call = await save();
    assert.equal(call.options.loudness, -16);
    assert.equal("normalize" in call.options || "gain_db" in call.options, false);

    await open("Make barcodes");
    await check("barcode-create");
    await choose("Convert subtitles", { format: "srt", count: 1 });
    await check("subtitle-convert");
    await choose("Add subtitles to video", { format: "webm", count: 2, more: ["srt"] });
    await check("subtitle-add");
    call = await save();
    assert.deepEqual([call.tool, call.options.to], ["subtitle-add", "webm"]);
    await choose("Extract subtitles", { format: "mkv", count: 1 });
    await check("subtitle-extract");
    await choose("Repair PDF", { format: "pdf", count: 1 });
    await check("pdf-repair");
    call = await save();
    assert.deepEqual([call.tool, call.options], ["pdf-repair", {}]);

    await choose("Convert video", { format: "mp4", count: 1 });
    await radio("Speed", "1.5×");
    call = await save();
    assert.equal(call.options.speed, 1.5);

    for (const e of errors) problems.push(`${width} ${theme}: ${e}`);
    await context.close();
  }
  await payloads();
} finally {
  await browser?.close();
  server.close();
}
assert.deepEqual(problems, []);
console.log(`New tool screens passed in ${engine}.`);
