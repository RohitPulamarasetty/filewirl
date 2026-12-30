// File tool settings contract with IPC doubles: what a visible setting sends to
// the engine, reset to defaults, and an action that stays in view. The engine
// itself is covered by its own tests.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { chooseOption, chosenOption, offeredOptions } from "./choose-option.mjs";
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

let browser;
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, reducedMotion: "reduce" });
  await context.addInitScript(() => {
    localStorage.setItem("filewirl-welcomed-v1", "yes");
    window.__format = "csv";
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
      transformCallback: () => 1,
      // Nothing serves this scheme here, so players fall back to stills.
      convertFileSrc: (id, scheme) => `${scheme}://localhost/${id}`,
      unregisterCallback: () => {},
      invoke: async (command, args) => {
        if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
        if (command === "choose_documents") {
          const format = window.__format;
          const file = (id, name) => ({ id, name: `${name}.${format}`, report: { family: ["mp4", "mkv"].includes(format) ? "video" : ["wav", "mp3"].includes(format) ? "audio" : format === "zip" ? "archive" : format === "gif" ? "image" : "data", format, bytes: window.__bytes ?? 100, details: [], items: [] } });
          return { files: [file("a", "one"), file("b", "two")].slice(0, window.__count ?? 2), rejected: [] };
        }
        if (command === "file_selection" || command === "pdf_selection" || command === "utility_selection") return [];
        if (command === "preview_text") return { text: `contents of ${args.id}`, truncated: false };
        if (command === "preview_table") await new Promise((done) => setTimeout(done, window.__previewDelay ?? 0));
        if (command === "preview_table") return { sheets: ["one"], sheet: "one", rows: [["a"]], total_rows: 1, total_columns: 1, delimiter: ",", notices: [] };
        if (command === "history_list") return { enabled: false, retention_days: 30, available: true, entries: [] };
        if (command === "audio_outputs") { await new Promise((done) => setTimeout(done, window.__slowEngine ?? 0)); window.__said = true; }
        if (command === "audio_outputs") return ["wav", "flac", "mp3", "opus", "m4a"];
        // Fewer than the registry lists, as an engine without some encoders would.
        if (command === "video_outputs") return ["webm", "mkv", "mp4", "gif"];
        // As on macOS, where the system rather than the engine writes MP4.
        if (command === "system_video_outputs") return ["mp4"];
        if (command === "aac_bitrates") return window.__aac ?? [];
        if (command === "video_codecs") return ["hevc", "prores"];
        if (command === "media_preview") return { seconds: window.__seconds ?? 90, details: [["Duration", "01:30"], ["Frame rate", "30 fps"]], frame: null, peaks: [10, 200, 90] };
        if (command === "clear_documents") return null;
        // Previews list contents or tags without writing, as the engine does.
        if (command === "run_file_tool" && args.options.preview) {
          const preview = args.tool === "archive-extract"
            ? [["docs/", "0"], ["docs/a.txt", "5"], ["docs/b.txt", "4"], ["top.txt", "3"]]
            : [["title", "Old"], ["artist", "Ana"], ["album", ""]];
          return { outputs: [], source_bytes: 1, notices: [], preview };
        }
        if (command === "run_file_tool") {
          window.__run = { tool: args.tool, options: args.options };
          return { outputs: [{ id: "o", name: "out", bytes: window.__saved ?? 1, directory: false }], source_bytes: 1, notices: [] };
        }
        return null;
      },
    };
  });
  const page = await context.newPage(), errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  const settings = page.getByRole("complementary", { name: "Settings", exact: true })
    // Under 980px the drawer is a dialog.
    .or(page.getByRole("dialog", { name: "Settings", exact: true }));
  const saveAs = settings.getByLabel("Save as");
  const open = async (title, format, query = title) => {
    await page.keyboard.press("Control+k");
    const palette = page.getByRole("dialog", { name: "Search Filewirl" });
    const box = (await palette.isVisible()) ? palette.getByRole("combobox") : page.getByRole("combobox", { name: "Find the right tool" });
    await box.fill(query);
    // Some titles aren't ranked first for their own words; pick those by name.
    if (query === title) await page.keyboard.press("Enter");
    else await page.getByRole("option", { name: new RegExp(`^\\s*${title}`) }).click();
    await page.getByRole("heading", { name: title, exact: true, level: 1 }).waitFor();
    await page.evaluate((f) => (window.__format = f), format);
    const choose = page.getByRole("button", { name: /^(Choose files|\+? ?Add files)$/ }).first();
    await choose.click();
    // Under 980px the settings are a drawer opened from the workspace.
    if ((page.viewportSize()?.width ?? 1280) < 980) await page.locator(".tw-settings-open").click();
    await settings.waitFor();
    await page.locator(".tool-action-bar button.primary").first().waitFor(); // the files are in, and the settings follow them
    await page.waitForTimeout(60);
  };
  const run = async () => {
    await page.evaluate(() => (window.__run = null));
    await page.locator(".tool-action-bar button.primary").click();
    await page.waitForFunction(() => window.__run);
    const options = await page.evaluate(() => window.__run.options);
    // The result replaces the form; go back to the settings before the next change.
    await page.getByRole("button", { name: "Change settings and run again" }).click();
    return options;
  };

  // A tool keeps Advanced as it was left, so it is only opened when it is closed.
  const advanced = async () => { const part = settings.locator("summary", { hasText: "Advanced" }); if (!(await part.evaluate((s) => s.parentElement.open))) await part.click(); };

  // Merge and clean send the chosen format; the engine picks each delimiter.
  await open("Clean CSV", "csv");
  assert.equal((await run()).to, "csv");
  await chooseOption(saveAs, "tsv");
  assert.deepEqual(await run(), { to: "tsv", trim: true, dedupe: true, drop_empty: true });
  await open("Merge CSV files", "tsv");
  await soon(() => chosenOption(saveAs), "tsv", "TSV input stays TSV");
  await chooseOption(saveAs, "csv");
  assert.equal((await run()).to, "csv");
  await open("Split CSV", "csv");
  assert.equal(await saveAs.count(), 0, "parts keep their format");

  // Text output from a spreadsheet carries the chosen line endings.
  await open("Convert spreadsheets", "xlsx");
  await chooseOption(saveAs, "txt");
  assert.equal(await settings.getByLabel("Line endings").isVisible(), false, "Advanced starts closed");
  await advanced();
  await chooseOption(settings.getByLabel("Line endings"), "crlf");
  assert.equal((await run()).line_endings, "crlf");

  // Layout controls appear only for formats that use them.
  await open("Convert data files", "json");
  await chooseOption(saveAs, "yaml");
  assert.equal(await settings.getByRole("radiogroup", { name: "Layout" }).count(), 0);
  assert.equal("pretty" in (await run()), false);
  await chooseOption(saveAs, "xml");
  // A text input can be read before converting.
  await page.getByRole("region", { name: "Contents of one.json" }).getByText("contents of a").waitFor();
  await settings.getByRole("radiogroup", { name: "Layout" }).waitFor();
  assert.equal(await settings.getByLabel("Indent").count(), 0);

  // TAR compresses nothing; Reset restores the opening settings.
  await open("Create an archive", "csv");
  await chooseOption(saveAs, "tar");
  assert.equal(await settings.getByLabel("Compression").count(), 0);
  await settings.getByRole("button", { name: "Reset", exact: true }).click();
  await soon(() => chosenOption(saveAs), "zip");
  await soon(() => chosenOption(settings.getByLabel("Compression")), "6");

  // A format with no stored mode drops "None".
  await chooseOption(settings.getByLabel("Compression"), "0");
  await chooseOption(saveAs, "tar.xz");
  assert.deepEqual(await offeredOptions(settings.getByLabel("Compression")), ["3", "6", "9"]);
  assert.equal((await run()).level, 3);

  // A long settings panel keeps its action on screen.
  await open("Edit a table", "csv");
  await page.evaluate(() => scrollTo(0, 0));
  const action = await page.locator(".tool-action-bar button.primary").boundingBox();
  assert.ok(action.y + action.height <= 720, `action below the window at ${action.y}`);
  // The shared action bar is anchored under the workspace, outside the scrolling settings panel,
  // and never covers the panel's own controls.
  const bar = await page.evaluate(() => {
    const b = document.querySelector(".tool-action-bar").getBoundingClientRect();
    const q = document.querySelector("[aria-label=Settings]").getBoundingClientRect();
    return { inWindow: b.bottom <= innerHeight + 0.5 && b.left >= -0.5 && b.right <= innerWidth + 0.5, coversPanel: b.top < q.bottom - 1 && b.bottom > q.top && b.left < q.right && b.right > q.left };
  });
  assert.ok(bar.inWindow, `the action bar leaves the window ${JSON.stringify(bar)}`);
  assert.ok(!bar.coversPanel, `the action bar covers the settings panel ${JSON.stringify(bar)}`);

  // Video: only writable formats, trimming by keyboard and honest quality.
  await open("Convert video", "mp4");
  assert.deepEqual(await offeredOptions(saveAs), ["mp4", "webm", "mkv", "gif"]);
  // The engine hands other videos to a Mac's converter, so an MKV can become an MP4.
  await open("Convert video", "mkv");
  assert.deepEqual(await offeredOptions(saveAs), ["mp4", "webm", "mkv", "gif"]);
  // A file the tool can't read is named in a notice inside the page's margins.
  await page.evaluate(() => (window.__format = "csv"));
  await page.getByRole("button", { name: /^\+? ?Add files$/ }).click();
  const notice = page.locator(".set-aside");
  await notice.waitFor();
  const [box, title] = [await notice.boundingBox(), await page.locator("section.heading:visible .heading-icon").boundingBox()];
  assert.ok(Math.abs(box.x - title.x) <= 4, `notice starts at ${box.x}, the page at ${title.x}`);
  await open("Convert video", "mkv");
  const preview = page.getByRole("group", { name: "Preview of one.mkv" });
  await preview.getByText("no still frame could be made").waitFor();
  const trimStart = preview.getByRole("slider", { name: "Trim start" });
  await trimStart.focus();
  await page.keyboard.press("PageUp");
  await page.keyboard.press("ArrowRight");
  await preview.getByRole("slider", { name: "Trim end" }).focus();
  await page.keyboard.press("PageDown");
  await chooseOption(saveAs, "webm");
  let sent = await run();
  assert.equal(sent.start, 5.03, "one picture past five seconds");
  assert.equal(sent.end, 85);
  assert.equal(sent.quality, "balanced");
  assert.equal("video_bitrate" in sent, false);
  await chooseOption(settings.getByRole("radiogroup", { name: "Quality" }), "custom");
  // Custom starts from a usable number; without one there is nothing to save with.
  const videoRate = settings.getByLabel("Bitrate (kbps)");
  assert.match(await videoRate.inputValue(), /^[1-9]\d+$/, "a custom bitrate starts filled in");
  assert.equal(await page.locator(".tool-action-bar button.primary").isDisabled(), false);
  await videoRate.fill("");
  assert.equal(await page.locator(".tool-action-bar button.primary").isDisabled(), true, "a custom bitrate is required");
  await videoRate.fill("4000");
  sent = await run();
  assert.deepEqual([sent.quality, sent.video_bitrate], ["high", 4000]);

  // A length that is not a whole tenth: the end handle still reaches the end,
  // from the keyboard and by dragging, so nothing is cut off unasked.
  await page.evaluate(() => (window.__seconds = 1.448));
  await open("Video to audio", "mp4");
  const short = page.getByRole("group", { name: "Preview of one.mp4" });
  await short.getByText("Drag either end to trim · 0:01.45").waitFor();
  const lastHandle = short.getByRole("slider", { name: "Trim end" });
  await lastHandle.focus();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  assert.equal((await run()).end, 1.4, "two pictures off the end");
  await lastHandle.focus();
  await page.keyboard.press("End");
  assert.equal((await run()).end ?? null, null, "End restores the whole length");
  const line = await short.locator(".timeline").boundingBox(), middle = line.y + line.height / 2;
  for (const [x, wanted] of [[0.5, "cut"], [1, "whole"]]) {
    const handle = await short.locator('[data-handle="end"]').boundingBox();
    await page.mouse.move(handle.x + handle.width / 2, middle);
    await page.mouse.down();
    await page.mouse.move(line.x + line.width * x + 8, middle, { steps: 4 });
    await page.mouse.up();
    assert.equal((await run()).end == null ? "whole" : "cut", wanted, `dragged to ${x}`);
  }
  await page.evaluate(() => delete window.__seconds);

  await open("Convert audio", "wav");
  await chooseOption(saveAs, "mp3");
  assert.equal((await run()).bitrate, 256, "the default stays at high quality");
  await chooseOption(settings.getByRole("radiogroup", { name: "Quality" }), "smaller");
  assert.equal((await run()).bitrate, 128);

  // Sample rates the encoder can't write are not offered or kept.
  await advanced();
  await chooseOption(saveAs, "wav");
  await chooseOption(settings.getByLabel("Sample rate"), "96000");
  await chooseOption(saveAs, "opus");
  assert.deepEqual(await offeredOptions(settings.getByLabel("Sample rate")), ["keep", "48000"]);
  assert.equal("sample_rate" in (await run()), false);
  await chooseOption(saveAs, "m4a");
  assert.deepEqual(await offeredOptions(settings.getByLabel("Sample rate")), ["keep", "22050", "44100", "48000"], "AAC holds at most 48 kHz");

  // Joining has no single recording to trim, fade or normalise, and a hidden
  // setting is not sent.
  await settings.getByLabel("Start").fill("1");
  await settings.getByLabel("Fade in").fill("1");
  await settings.getByLabel("Normalise loudest peak to -1 dB").check();
  await settings.getByLabel("Combine into one file").check();
  assert.equal(await settings.getByLabel("Start").count(), 0);
  assert.equal(await settings.getByLabel("Fade in").count(), 0);
  const joined = await run();
  assert.equal("start" in joined || "fade_in" in joined || "normalize" in joined, false);
  await settings.getByRole("button", { name: "Reset", exact: true }).click();

  // Settings made for one tool do not follow into another.
  await advanced();
  await chooseOption(settings.getByLabel("Channels"), "1");
  await open("Video to audio", "mp4", "extract audio from video");
  const fresh = await run();
  assert.equal("channels" in fresh, false);
  assert.equal(fresh.bitrate, 256);

  await open("Video to pictures", "mp4", "save a thumbnail");
  const frame = page.getByRole("slider", { name: "Frame time" });
  await frame.focus();
  await page.keyboard.press("ArrowRight");
  assert.equal((await run()).start, 0.03, "the second picture");
  await chooseOption(settings.getByLabel("Save", { exact: true }), "many");
  await settings.getByLabel("Pictures per second").fill("60");
  assert.equal(await page.locator(".tool-action-bar button.primary").isDisabled(), true, "not silently lowered to 30");

  // Aspect ratio is sent with how to reach it, and only when chosen.
  await open("Convert video", "mkv");
  assert.equal("aspect" in (await run()), false);
  await advanced();
  await chooseOption(settings.getByLabel("Aspect ratio"), "1:1");
  await chooseOption(settings.getByLabel("Fit by"), "pad");
  sent = await run();
  assert.deepEqual([sent.aspect, sent.fit], ["1:1", "pad"]);

  await open("Split video", "mp4", "split video into parts");
  sent = await run();
  assert.equal(sent.segment, 60);
  assert.equal("aspect" in sent, false);
  await settings.getByLabel("Length of each part").fill("1:30");
  assert.equal((await run()).segment, 90);

  // MP4 is saved by the Mac's converter here. The engine refuses a quality with it, so none is
  // offered or sent; formats the engine writes itself keep the choice.
  const qualities = settings.getByRole("radiogroup", { name: "Quality" });
  for (const [title, search] of [["Split video", "split video into parts"], ["Join videos", "join videos"]]) {
    await open(title, "mp4", search);
    sent = await run();
    assert.equal(sent.to, "mp4");
    assert.equal("quality" in sent, false, `${title} sends a quality the Mac's converter refuses`);
    assert.equal(await qualities.count(), 0, `${title} offers a quality that cannot be used`);
    await chooseOption(settings.getByLabel("Save as"), "mkv");
    assert.equal((await run()).quality, "balanced", title);
  }
  assert.equal("segment" in sent, false);

  await open("Convert audio", "wav");
  await advanced();
  await chooseOption(settings.getByLabel("Speed"), "1.5");
  await settings.getByLabel("Shorten silences").check();
  sent = await run();
  assert.deepEqual([sent.speed, sent.remove_silence, sent.silence_db, sent.silence_seconds], [1.5, true, -45, 0.7]);

  await open("Split audio", "wav", "split mp3");
  sent = await run();
  assert.equal(sent.segment, 600);
  assert.equal("speed" in sent || "remove_silence" in sent, false);

  await open("Edit a GIF", "gif", "resize gif");
  assert.deepEqual(await run(), {});
  await chooseOption(settings.getByLabel("Width"), "480");
  await chooseOption(settings.getByLabel("Speed"), "2");
  await advanced();
  await chooseOption(settings.getByLabel("Colours"), "64");
  assert.deepEqual(await run(), { size: 480, speed: 2, colors: 64 });

  // One file shows its tags; only what changed is written, "" removes.
  await page.getByRole("button", { name: "Clear", exact: true }).click().catch(() => {});
  await page.evaluate(() => (window.__count = 1));
  await open("Edit audio tags", "mp3", "id3 tags");
  await page.waitForFunction(() => [...document.querySelectorAll("input")].some((i) => i.value === "Old"));
  assert.equal(await page.locator(".tool-action-bar button.primary").isDisabled(), true);
  await settings.getByLabel("Title").fill("New");
  await settings.getByLabel("Artist", { exact: true }).fill("");
  assert.deepEqual((await run()).tags, { title: "New", artist: "" });

  // Ticking a folder extracts it; nothing ticked extracts everything.
  await open("Extract an archive", "zip", "unzip");
  const contents = page.getByRole("list", { name: "Contents of the archive" });
  await contents.waitFor();
  assert.equal("entries" in (await run()), false);
  await contents.getByRole("button", { name: "Open folder docs" }).click();
  await contents.getByRole("checkbox", { name: "a.txt" }).check();
  assert.deepEqual((await run()).entries, ["docs/a.txt"]);
  await contents.getByRole("checkbox", { name: "docs/" }).check();
  assert.equal(await contents.getByRole("checkbox", { name: "a.txt" }).isDisabled(), true);
  assert.deepEqual((await run()).entries, ["docs"]);

  // A result stays until the person changes something. Forgetting the archive's
  // password, or a preview that arrives after the run, is not such a change.
  const stays = async (what) => {
    await page.locator(".tool-action-bar button.primary").click();
    const again = page.getByRole("button", { name: "Change settings and run again" });
    await again.waitFor();
    await page.waitForTimeout(900);
    assert.equal(await again.count(), 1, `${what}: the result went away by itself`);
    await again.click();
  };
  await contents.getByRole("checkbox", { name: "docs/" }).check();
  await settings.getByLabel("Password", { exact: false }).first().fill("secret");
  await page.waitForTimeout(500);
  await contents.getByRole("checkbox", { name: "top.txt" }).check();
  await stays("a protected archive");
  await page.evaluate(() => (window.__previewDelay = 500));
  await open("Split CSV", "csv");
  await stays("a slow table preview");
  await page.evaluate(() => (window.__previewDelay = 0));

  await open("Check an archive", "zip", "check zip for damage");
  assert.deepEqual(await run(), {});

  // Shared controls. A part size has a unit, common sizes and a limit.
  await page.evaluate(() => (window.__count = 2));
  await page.evaluate(() => (window.__count = 1));
  await page.evaluate(() => (window.__bytes = 3000 * 1_000_000));
  await open("Split a file", "csv", "split a file into parts");
  assert.equal((await run()).part_bytes, 100 * 1_000_000);
  await chooseOption(settings.getByRole("radiogroup", { name: "Common part sizes" }), "25");
  assert.equal((await run()).part_bytes, 25 * 1_000_000);
  const size = settings.getByRole("spinbutton", { name: "Part size" });
  await settings.getByRole("radiogroup", { name: "Part size unit" }).getByRole("radio", { name: "GB" }).check();
  assert.equal(await size.inputValue(), "0.025", "changing the unit keeps the size");
  await size.fill("2");
  assert.equal((await run()).part_bytes, 2000 * 1_000_000);
  await size.fill("0");
  assert.equal(await size.getAttribute("aria-invalid"), "true");
  assert(await page.locator(".tool-action-bar button.primary").isDisabled());
  await size.fill("4");
  await page.getByText(/is smaller than one part/).first().waitFor();
  assert(await page.locator(".tool-action-bar button.primary").isDisabled(), "one part is no split");
  // A small file starts with a part size that splits it.
  await page.evaluate(() => (window.__bytes = 6 * 1_000_000));
  await open("Split a file", "csv", "split a file into parts");
  assert.equal((await run()).part_bytes, 3 * 1_000_000);
  await page.evaluate(() => delete window.__bytes);
  // A result counts 1 MB as 1,000,000 bytes, as History and Finder do.
  await page.evaluate(() => (window.__saved = 9_837_566));
  await open("Check an archive", "zip", "check zip for damage");
  await page.locator(".tool-action-bar button.primary").click();
  await page.getByText(/\b9\.8 MB/).first().waitFor();
  await page.getByRole("button", { name: "Change settings and run again" }).click();
  await page.evaluate(() => delete window.__saved);

  // A stepper moves by buttons and keys, explains a bad value and resets.
  await open("Split CSV", "csv");
  const rows = settings.getByRole("spinbutton", { name: "Rows per file" });
  await rows.fill("5");
  await rows.press("ArrowUp");
  assert.equal((await run()).rows_per_file, 6);
  await rows.fill("0");
  assert.equal(await rows.getAttribute("aria-invalid"), "true");
  await settings.getByText("Use 1 to 100,000,000.", { exact: true }).waitFor();
  assert(await page.locator(".tool-action-bar button.primary").isDisabled(), "never silently raised");
  await settings.getByRole("button", { name: "Reset Rows per file to 1000" }).click();
  assert.equal(await rows.inputValue(), "1000");

  // Switches and segmented choices work from the keyboard.
  await open("Clean CSV", "csv");
  const trimSwitch = settings.getByRole("switch", { name: "Trim spaces around values" });
  await trimSwitch.focus();
  await page.keyboard.press("Space");
  assert.equal((await run()).trim, false);
  await page.evaluate(() => (window.__count = 2));
  await open("Join videos", "mp4", "join videos");
  await chooseOption(settings.getByLabel("Save as"), "mkv");
  const quality = settings.getByRole("radiogroup", { name: "Quality" });
  await quality.getByRole("radio", { name: "Balanced" }).focus();
  await page.keyboard.press("ArrowRight");
  assert.equal((await run()).quality, "high");

  // No control spills out of the panel in a narrow window.
  await page.setViewportSize({ width: 360, height: 720 });
  await open("Convert audio", "wav");
  await advanced();
  const spill = await page.evaluate(() => {
    const panel = document.querySelector(".tw-settings").getBoundingClientRect();
    return [...document.querySelectorAll(".tw-settings :is(input, button, label, .segmented, .preset-card)")]
      .filter((el) => { const box = el.getBoundingClientRect(); return box.width > 1 && (box.right > panel.right + 1 || box.left < panel.left - 1); })
      .map((el) => el.outerHTML.slice(0, 80));
  });
  assert.deepEqual(spill, []);

  // A search opens the tool before the engine has said what it can write. Its answer decides:
  // "wav to mp3" saves MP3, and a tool opened by name gets its usual format, not the first guess.
  await context.addInitScript(() => (window.__slowEngine = 500));
  await page.setViewportSize({ width: 1280, height: 720 });
  for (const [query, format] of [["wav to mp3", "mp3"], ["Convert audio", "m4a"]]) {
    await page.reload();
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await open("Convert audio", "wav", query);
    await page.waitForFunction(() => window.__said); // the engine has answered
    await page.waitForTimeout(200);
    assert.equal((await run()).to, format, `“${query}” with a slow engine`);
  }

  // Windows' AAC encoder has a few bitrates only: just those are offered, and the cards name what will be used.
  await context.addInitScript(() => { window.__slowEngine = 0; window.__aac = [[96, 128, 160, 192], [96, 128, 160, 192, 256]]; });
  await page.reload();
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  await open("Convert audio", "wav");
  await page.getByText("High quality").locator("xpath=ancestor::label").getByText("256 kbps").waitFor();
  await page.getByRole("radiogroup", { name: "Quality" }).getByText("Custom", { exact: true }).click();
  assert.equal((await run()).bitrate, 256);
  await page.getByRole("combobox", { name: "Bitrate" }).click();
  assert.deepEqual((await page.getByRole("option").allTextContents()).map((t) => parseInt(t)), [96, 128, 160, 192, 256]);
  await page.keyboard.press("Escape");
  // It has two sample rates as well.
  assert.deepEqual(await offeredOptions(settings.getByLabel("Sample rate")), ["keep", "44100", "48000"]);
  // In mono it stops earlier.
  await settings.getByRole("radiogroup", { name: "Channels" }).getByText("Mono", { exact: true }).click();
  await page.getByRole("combobox", { name: "Bitrate" }).click();
  assert.deepEqual((await page.getByRole("option").allTextContents()).map((t) => parseInt(t)), [96, 128, 160, 192]);
  await page.keyboard.press("Escape");
  assert.equal((await run()).bitrate, 192, "256 was asked for, 192 is the nearest there is in mono");

  assert.deepEqual(errors, []);
  console.log("File tool settings contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
