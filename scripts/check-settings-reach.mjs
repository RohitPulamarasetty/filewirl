// Every setting of every tool reaches the job: each control is changed as a person
// would, the tool is run, and the request handed to the engine must differ from the
// one before. A control that changes only the screen is a setting that does nothing.
// Running again must ask for the same, Reset must bring back the first request, each
// file chip must show its file, hurried presses start one job, and Clear must empty the tool.
//
//   node scripts/check-settings-reach.mjs
//   FILEWIRL_ONLY=convert,pdf-watermark FILEWIRL_LIST=1 node scripts/check-settings-reach.mjs
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
// This asks whether a setting reaches the job, not how fast. A control that is missing or covered still fails.
const PATIENCE = 10_000;
const only = process.env.FILEWIRL_ONLY?.split(",");
const [part, parts] = (process.env.FILEWIRL_PART ?? "1/1").split("/").map(Number);
const tools = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"))
  .filter((t) => !only || only.includes(t.id))
  // Audio and video tools once more on a computer that writes neither AAC nor H.264.
  .flatMap((t) => (/^(audio|video)-(convert|merge|split|audio)$/.test(t.id) ? [t, { ...t, open: true }] : [t]))
  .filter((_, i) => i % parts === part - 1);
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  const body = path.startsWith(web + sep) && types[extname(path)] ? await readFile(path).catch(() => null) : null;
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "chromium" ? chromium : webkit).launch();
const problems = [], reached = [], notes = [];
let hurried = 0;
const untried = []; // tools whose button could not be pressed here

const runs = ".tool-action-bar button.primary:visible, button.run:visible, .utility-actions button.choose:visible";
const fields = 'main :is(input:not([type="file"]), select, textarea, [role="combobox"]):visible';
/** These open other settings, write the same size in another unit, or lead to another tool. */
const doors = /^Custom|^(KB|MB|GB|Freeform|Range)$|^[\w ]+ tool$/;
/** Controls of the view, not of the job. */
const views = /zoom|^page$|^page \d|go to page|seek|volume$|look at|find in|search|filter|choose a frame|reveal|divider|select (all|page)|^sort|rows per|column to|sheet shown/i;

/** Reset empties what these cannot run without: words, margins, tags or marks. */
const needsWork = new Set(["watermark", "pdf-crop", "audio-tags", "pdf-sign", "pdf-redact", "pdf-header-footer", "redact", "pdf-image-watermark", "pdf-fill", "pdf-protect"]);

const describe = (el) => {
  const text = (n) => (n?.textContent ?? "").trim().replace(/\s+/g, " ");
  const kind = el.getAttribute("role") === "combobox" ? "list" : el.tagName === "INPUT" ? el.type : el.tagName.toLowerCase();
  const own = el.getAttribute("aria-label") || [...(el.labels ?? [])].map(text).join(" ") || text(document.getElementById(el.getAttribute("aria-labelledby")?.split(" ")[0])) || el.placeholder || "";
  const group = el.closest("fieldset")?.querySelector("legend") ?? null;
  const set = el.closest('[role="radiogroup"], [role="group"]')?.getAttribute("aria-label") ?? text(group);
  return { kind, name: own.slice(0, 70), set: set.slice(0, 40), off: el.disabled || el.readOnly || el.getAttribute("aria-disabled") === "true", on: !!el.checked,
    value: el.value, min: el.min, max: el.max, step: el.step, view: !!el.closest(".preview-zoom, .combine-zoom, .transport, .pager, .page-viewer, .tw-top, .tool-action-bar") };
};

/** Where two requests part, for the message. */
function difference(a, b) {
  let i = 0;
  while (a[i] === b[i] && i < a.length) i++;
  return `…${a.slice(Math.max(0, i - 40), i + 30)}… became …${b.slice(Math.max(0, i - 40), i + 30)}…`;
}

/** The settings are locked while a tool works. Nothing is looked at or changed until they open again. */
const idle = (page) => page.waitForFunction(() => !document.querySelector(".tool-action-bar.is-busy"), null, { timeout: PATIENCE });

/** Presses a choice and makes sure it took. The input lies under its label, so only that is waived. */
async function press(el) {
  const before = await el.isChecked();
  await el.waitForElementState("enabled", { timeout: PATIENCE });
  await el.waitForElementState("stable", { timeout: PATIENCE });
  await el.click({ force: true, timeout: PATIENCE });
  // A choice that is no longer there was replaced by what it brought.
  if (!(await within(2000, () => el.isChecked().then((now) => now !== before, () => true)))) throw new Error("the click changed nothing");
}

/** `el` is the element itself, not its place in a list that a setting may lengthen. */
async function change(page, el, d) {
  if (d.kind === "checkbox" || d.kind === "radio") return press(el);
  if (d.kind === "range" || d.kind === "number") {
    const min = d.min === "" ? 0 : Number(d.min), max = d.max === "" ? 1e4 : Number(d.max), step = Number(d.step) || 1, now = Number(d.value) || 0;
    const to = now + step * 2 <= max ? Math.max(min, now + step * 2) : Math.max(min, now - step * 2);
    await el.fill(String(Number(to.toFixed(4))), { timeout: PATIENCE });
    if (d.kind !== "number") return;
    await el.evaluate((n) => n.blur());
    // A field may hold a number to what the file allows, such as a crop to its picture: then go down instead.
    await page.waitForTimeout(40);
    if (to > now && Number(await el.inputValue()) === now && now - step * 2 >= min) { await el.fill(String(now - step * 2), { timeout: PATIENCE }); await el.evaluate((n) => n.blur()); }
    return;
  }
  if (d.kind === "color") return el.fill(d.value === "#13579b" ? "#2468ac" : "#13579b");
  if (d.kind === "list") {
    await el.click({ timeout: PATIENCE });
    const others = page.locator('[role="option"]:visible:not([aria-selected="true"]):not([aria-disabled="true"])');
    if (await others.count()) return others.first().click({ timeout: PATIENCE });
    await page.keyboard.press("Escape");
    return "one choice";
  }
  if (d.kind === "select") {
    const values = await el.$$eval("option:not(:disabled)", (all) => all.map((o) => o.value));
    const next = values.find((v) => v !== d.value);
    return next === undefined ? "one choice" : el.selectOption(next);
  }
  // Text, by what the field asks for.
  const text = /hex|colour|color/i.test(d.name) ? "#ABCDEF" : /start|from/i.test(d.name) && /time|trim|start/i.test(d.name) ? "0:01" : /^end|until/i.test(d.name) ? "0:05" : /page/i.test(d.name) ? "1-2"
    : /date/i.test(d.name) ? "2026-05-02" : /password/i.test(d.name) ? `${d.value || "correct horse"} x` : d.kind === "date" ? "2026-05-02" : /^\d+$/.test(d.value) ? String(Number(d.value) + 1) : `${d.value}7`;
  await el.fill(text, { timeout: PATIENCE });
  return el.evaluate((n) => n.blur());
}

try {
  const waiting = [...tools];
  await Promise.all(Array.from({ length: Number(process.env.FILEWIRL_WORKERS ?? 4) }, async () => {
    const context = await browser.newContext({ viewport: { width: 1280, height: 1000 }, reducedMotion: "reduce", locale: "en-US" });
    await context.addInitScript(toolDoubles);
    await context.addInitScript(() => {
      // Every request that starts a job, without its channels.
      window.__jobs = [];
      const real = window.__TAURI_INTERNALS__.invoke;
      window.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (args?.progress && !args?.options?.preview && command !== "preview_edits") {
          const { progress, ...rest } = args;
          window.__jobs.push(command + JSON.stringify(rest));
          if (window.__hold) return new Promise(() => {});
          throw "Stopped by the test.";
        }
        return real(command, args);
      };
    });
    const page = await context.newPage();
    page.setDefaultTimeout(5000);
    for (let tool; (tool = waiting.shift()); ) {
      const bad = (what) => problems.push(`${tool.id}${tool.open ? " (open formats)" : ""}: ${what}`);
      try {
        const load = async () => {
          await page.goto(tool.open ? `${base}/?open-formats` : base);
          await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
          await page.evaluate((id) => (window.__tool = id), tool.id);
          await page.keyboard.press("Control+k");
          await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
          await page.keyboard.press("Enter");
          await page.getByRole("heading", { level: 1, name: tool.title }).waitFor();
          const main = page.locator("main"), set = async (label, value) => {
            const box = main.getByLabel(label).and(page.locator("input:visible, textarea:visible")).first();
            await box.waitFor({ timeout: PATIENCE }); // it may come with the file, whenever that is read
            if (!(await box.inputValue())) await box.fill(value);
          };
          if (tool.id === "qr-create") await set("Text or link", "https://example.com");
          if (tool.id === "barcode-create") await set("Text or number", "4006381333931");
          await page.locator("main :is(button.choose, button.text-link):visible").filter({ hasText: /^(Choose (files|images|image|PDFs|PDF|GIF)|Use a list of lines( instead)?)$/ }).first().click();
          await page.waitForTimeout(450);
          if (/^pdf-(un)?(protect|lock)/.test(tool.id)) for (const box of await main.locator('input[type="password"]:visible').all()) await box.fill("correct horse");
          if (["pdf-watermark", "watermark"].includes(tool.id)) await set("Text", "Draft");
          if (tool.id === "pdf-header-footer") await set("Centre", "Annual report");
          if (tool.id === "pdf-fill") await set("Full name", "Alex Morgan");
          if (["pdf-sign", "pdf-redact"].includes(tool.id)) {
            const add = main.getByRole("button", { name: /^(Date|Add in the middle of the page|Add area|Add an area to this page)$/ }).first();
            if (await add.count()) await add.click();
          }
          // Tools that wait for a first step.
          const press = async (name) => { const b = main.getByRole("button", { name }).first(); if (await b.count()) await b.click({ force: true }); };
          if (tool.id === "pdf-extract") await press("Select all");
          if (tool.id === "pdf-rotate") { await main.locator(".pdf-page-card").first().hover(); await press("Rotate page 1 right"); }
          if (tool.id === "pdf-crop") { const top = main.getByRole("spinbutton", { name: /top/i }).first(); await top.fill("10"); await top.blur(); }
          if (tool.id === "pdf-image-watermark") await main.locator('input[type="file"]').first().setInputFiles(resolve(root, "website/assets/icon-192.png"));
          if (tool.id === "audio-tags") await main.getByLabel("Title", { exact: true }).first().fill("Morning");
          if (tool.id === "redact") {
            const box = await main.locator(".image-stage, .redact-stage, .stage-frame").filter({ visible: true }).first().boundingBox();
            await page.mouse.move(box.x + box.width * 0.45, box.y + box.height * 0.45);
            await page.mouse.down();
            await page.mouse.move(box.x + box.width * 0.55, box.y + box.height * 0.6, { steps: 5 });
            await page.mouse.up();
          }
          for (const closed of await page.locator("main details:not([open]) > summary:visible").all()) await closed.click({ timeout: 800 }).catch(() => {});
        };
        /** A button that is off says why, so nobody has to guess what is missing. */
        const explained = async (after) => {
          const says = () => page.locator(runs).first().evaluate((b) => !b.disabled || !b.closest(".tool-action-bar") || !!b.closest(".tool-action-bar").querySelector(".action-problem")?.textContent.replace("Stopped by the test.", "").trim()).catch(() => true);
          if (!(await within(2000, says))) bad(`${after}: the button is off and nothing says why`);
        };
        /** Runs the tool and returns the request, or why there was none. */
        const ask = async () => {
          const button = page.locator(runs).first();
          if (!(await button.count())) return { none: "no run button" };
          await page.waitForTimeout(60);
          // Some work their plan out again before they can run.
          if (!(await within(2000, () => button.isEnabled()))) return { none: "cannot run" };
          await page.evaluate(() => (window.__jobs.length = 0));
          await button.click({ timeout: PATIENCE });
          await within(3000, async () => {
            if (await page.evaluate(() => window.__jobs.length)) return true;
            const confirm = page.locator("dialog[open]").getByRole("button").last();
            if (await confirm.isVisible().catch(() => false)) await confirm.click().catch(() => {});
            return false;
          });
          await idle(page);
          const job = await page.evaluate(() => window.__jobs.join("\n"));
          return job ? { job } : { none: "nothing was asked for" };
        };
        await load();
        let last = await ask();
        const first = last.job;
        if (last.none) notes.push(`${tool.id}: ${last.none} when loaded`);
        const done = new Set();
        for (let round = 0; round < (process.env.FILEWIRL_SKIP_SETTINGS ? 0 : 90); round++) {
          let next;
          for (const el of await page.locator(fields).elementHandles()) {
            const d = await el.evaluate(describe).catch(() => null);
            if (!d || d.off || d.view || views.test(d.name) || d.set === "Find" || (tool.id === "pdf-redact" && /^(Match case|Whole words only|Words to find)$/.test(d.name)) || doors.test(d.name) || (d.kind === "radio" && d.on)) continue;
            const key = [d.kind, d.set, d.name.replace(/\d+/g, "#")].join("|");
            if (done.has(key)) continue;
            done.add(key);
            next = [el, d];
            break;
          }
          if (!next) break;
          const [el, d] = next, name = `${d.kind} "${[d.set, d.name].filter(Boolean).join(" / ")}"`;
          let result;
          try { result = await change(page, el, d); } catch (e) { bad(`${name} could not be changed: ${e.message.split("\n")[0]}`); continue; }
          if (result === "one choice") continue;
          await explained(name);
          if (/folder/i.test(d.name) && d.kind === "radio") {
            const pick = page.locator("main").getByRole("button", { name: /^(Choose|Change|Select).*folder/i }).first();
            if (await pick.waitFor({ timeout: 1500 }).then(() => true, () => false)) await pick.click();
          }
          let now = await ask();
          // A change that reads the file again answers a moment later.
          for (let i = 0; i < 6 && now.job && now.job === last.job; i++) { await page.waitForTimeout(400); now = await ask(); }
          if (now.none) { notes.push(`${tool.id}: ${name}, then ${now.none}`); if (last.job) { await load(); last = await ask(); } continue; }
          if (now.job === last.job) bad(`${name} does not change the job`);
          else reached.push(`${tool.id}: ${name}`);
          last = now;
          // Back on, so the settings it brings with it are tried too.
          if (d.kind === "checkbox" && d.on) { await press(el); last = await ask(); }
        }
        if (last.job) {
          await page.waitForTimeout(350);
          const again = await ask();
          if (again.job !== last.job) bad(`running it again asks for something else (${again.none ?? difference(last.job, again.job)})`);
        }
        const reset = page.locator("main").getByRole("button", { name: "Reset", exact: true }).first();
        if (first && (await reset.count()) && (await reset.isEnabled())) {
          // Past what the last run reads again: that would put back what Reset loses.
          await page.waitForTimeout(600);
          await reset.click();
          let now = await ask();
          // The folder chosen for results is kept on purpose; a tool that needs words of its own waits for them again.
          const settled = (job) => job?.replaceAll('"d1"', "null");
          for (let i = 0; i < 6 && settled(now.job) !== settled(first) && !needsWork.has(tool.id); i++) { await page.waitForTimeout(400); now = await ask(); }
          if (settled(now.job) !== settled(first) && !(now.none === "cannot run" && needsWork.has(tool.id))) bad(`Reset does not bring back the first settings (${now.none ?? difference(first, now.job)})`);
        }
        await load();
        for (const chip of await page.locator(".tw-pick-chip:visible").all()) {
          await chip.click();
          if (!(await within(2000, async () => (await chip.getAttribute("aria-pressed")) === "true"))) bad(`the file chip "${(await chip.innerText()).trim()}" does nothing`);
        }
        // Pressed three times in a hurry, it starts one job, and says it is working when come back to.
        const button = page.locator(runs).first();
        const ready = first && await button.elementHandle({ timeout: 800 }).then((el) => el.waitForElementState("enabled", { timeout: 2000 })).then(() => true, () => false);
        if (!ready) untried.push(tool.id);
        if (ready) {
          await page.evaluate(() => { window.__hold = true; window.__jobs.length = 0; });
          await button.evaluate((el) => { el.click(); el.click(); });
          await page.waitForTimeout(60);
          await button.click({ timeout: 150, noWaitAfter: true }).catch(() => {});
          const sure = page.locator("dialog[open]").getByRole("button").last();
          if (await sure.isVisible().catch(() => false)) await sure.evaluate((el) => { el.click(); el.click(); });
          const started = () => page.evaluate(() => window.__jobs.length);
          await within(3000, started);
          await page.waitForTimeout(150); // time for a second one, if there is one
          hurried += (await started()) === 1;
          if ((await started()) !== 1) bad(`pressing the button again and again starts ${await started()} jobs`);
          const stop = page.getByRole("button", { name: /^(Cancel|Stop)/ }).filter({ visible: true });
          if (!(await within(2000, () => stop.count()))) bad("nothing to cancel with while it works");
          await page.getByRole("button", { name: "Home", exact: true }).first().click({ timeout: 800 }).catch(() => {});
          await page.waitForTimeout(100);
          await page.getByRole("button", { name: "Go back" }).first().click({ timeout: 800 }).catch(() => {});
          await page.waitForTimeout(150);
          if (!(await within(2000, () => stop.count()))) bad("coming back during a run, nothing shows that it is still working");
          if ((await started()) !== 1) bad("leaving and coming back starts another job");
          await load();
        }
        const clear = page.getByRole("button", { name: "Clear all files" }).first();
        if (await clear.count()) {
          await clear.click();
          const sure = page.getByRole("button", { name: "Discard and clear" }).first();
          if (await sure.isVisible().catch(() => false)) await sure.click();
          if (!(await within(2000, async () => !(await clear.isVisible().catch(() => false))))) bad("Clear all files leaves them there");
        } else if (await page.locator(".tw-tray").count()) bad("has files but no way to clear them");
      } catch (e) {
        bad(e.message.split("\n").slice(0, 2).join(" "));
      }
    }
  }));
} finally {
  await browser.close();
  server.close();
}
if (process.env.FILEWIRL_LIST) console.log([...reached, "--", ...notes].join("\n"));
if (problems.length) {
  console.error(problems.sort().join("\n"));
  console.error(`${problems.length} problems; ${reached.length} settings reach their job.`);
  process.exit(1);
}
const unexplained = untried.filter((id) => id !== "pdf-unlock"); // the test page holds no locked PDF
if (unexplained.length) { console.error(`Not ready to run: ${unexplained.join(", ")}`); process.exit(1); }
console.log(`✓ Settings: ${reached.length} in ${tools.length} tools change the job they start; ${hurried} tools start one job however often the button is pressed`);
