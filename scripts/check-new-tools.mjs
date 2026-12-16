// The screens of the newer tools: each is opened from search, used, and what it
// sends to the native side is compared with what the engine reads. The native
// side is doubled; engine output is verified by the tool and setting sweeps.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile, stat } from "node:fs/promises";
import { resolve, extname, sep, join } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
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
  const info = { pages: 3, version: "1.7", bytes: 360000, title: null, author: null, subject: null, keywords: null, creator: null, producer: null, xmp: false, outlines: true, forms: true, tagged: false, protected: false, links: false, sizes: Array.from({ length: 3 }, () => [595, 842, 0]) };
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
      if (command === "pdf_selection") return [{ id: "p1", name: "agreement.pdf", info }];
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
        const family = (f) => (["mp4", "mkv", "mov"].includes(f) ? "video" : ["mp3", "wav", "m4a"].includes(f) ? "audio" : "document");
        const formats = [format, ...(window.__files.more ?? Array(count - 1).fill(format))];
        return { files: formats.map((f, i) => ({ id: `f${i}`, name: `clip-${i}.${f}`, report: { family: family(f), format: f, bytes: 4_000_000, details: [], items: [] } })), rejected: [] };
      }
      if (command === "clear_documents" || command === "clear_pdfs") return null;
      if (["file_selection", "utility_selection"].includes(command)) return [];
      if (command === "history_list") return { enabled: false, retention_days: 30, available: true, entries: [] };
      if (command === "audio_outputs") return ["wav", "flac", "mp3", "opus", "m4a"];
      if (command === "video_outputs") return ["mp4", "mov", "webm", "mkv", "gif"];
      if (command === "system_video_outputs") return [];
      if (command === "media_preview") return { seconds: 90, details: [["Duration", "01:30"]], frame: null, peaks: [10, 200, 90] };
      if (command === "run_file_tool") return { outputs: [{ id: "o2", name: "result", bytes: 1000, directory: false }], source_bytes: 4_000_000, notices: [] };
      return null;
    },
  };
}

let browser;
const problems = [];
try {
  browser = await { chromium, webkit }[engine].launch({ headless: true });
  for (const [width, theme] of [[1280, "light"], [1280, "dark"], [390, "light"]]) {
    const context = await browser.newContext({ viewport: { width, height: 900 }, colorScheme: theme, reducedMotion: "reduce" });
    await context.addInitScript(doubles);
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    const settings = () => page.locator(".pdf-settings:visible");
    const run = () => settings().locator("button.run");
    const open = async (title) => {
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(title);
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { level: 1, name: title }).waitFor();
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
    assert.equal((await last()).args.kind, "signature");
    await settings().getByRole("button", { name: "Date", exact: true }).click();
    await settings().getByRole("button", { name: "Duplicate" }).click();
    await settings().getByRole("button", { name: "Delete", exact: true }).click();
    await settings().getByRole("button", { name: "Highlight" }).click();
    const paper = page.locator(".pdf-editor-board .stage-paper");
    await paper.scrollIntoViewIfNeeded();
    const box = await paper.boundingBox();
    await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.6, box.y + box.height * 0.32, { steps: 4 });
    await page.mouse.up();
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
    const files = () => page.locator(".files-tools:visible .pdf-settings");
    const choose = async (title, wanted) => {
      await open(title);
      await page.evaluate((w) => (window.__files = w), wanted);
      const clear = page.locator(".selection-bar:visible").getByRole("button", { name: "Clear" });
      if (await clear.count()) await clear.click();
      await page.getByRole("button", { name: "Choose files" }).click();
    };
    const save = async () => {
      await files().locator("button.run").click();
      await page.waitForFunction(() => window.__calls.at(-1)?.command === "run_file_tool");
      return (await last()).args;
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

    await choose("Convert video", { format: "mp4", count: 1 });
    await radio("Speed", "1.5×");
    call = await save();
    assert.equal(call.options.speed, 1.5);

    for (const e of errors) problems.push(`${width} ${theme}: ${e}`);
    await context.close();
  }
} finally {
  await browser?.close();
  server.close();
}
assert.deepEqual(problems, []);
console.log(`New tool screens passed in ${engine}.`);
