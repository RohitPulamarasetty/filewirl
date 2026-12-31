// Every tool with files loaded, at the app's normal and minimum window size, in
// light and dark: its screen, the chooser's loading state, progress, failure and
// success. Fails on script errors, axe violations, sideways scrolling, controls
// outside the window, clipped button text, a run button that stays hidden at the
// end of the page, keyboard traps and focus that cannot be seen. Native answers
// are doubles (tool-doubles.mjs); drag and drop is driven through the same
// channel messages the native side sends.
//
//   node scripts/check-tool-screens.mjs
//   FILEWIRL_SHOTS=/tmp/screens FILEWIRL_ONLY=convert,pdf-merge node scripts/check-tool-screens.mjs
//   FILEWIRL_TEST_BROWSER=webkit|firefox …  FILEWIRL_SIZES=tablet …
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile, stat } from "node:fs/promises";
import { resolve, extname, sep, join } from "node:path";
import { chromium, firefox, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { misnamed } from "./ui-names.mjs";
import { still, within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const window_ = JSON.parse(await readFile(resolve(root, "apps/studio/src-tauri/tauri.conf.json"), "utf8")).app.windows[0];
const shots = process.env.FILEWIRL_SHOTS && resolve(process.env.FILEWIRL_SHOTS);
const only = process.env.FILEWIRL_ONLY?.split(",");
const engine = ["webkit", "firefox"].includes(process.env.FILEWIRL_TEST_BROWSER) ? process.env.FILEWIRL_TEST_BROWSER : "chromium";
const launcher = { chromium, firefox, webkit }[engine];
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
let playable = null;
if (process.env.FILEWIRL_PLAYABLE) {
  // A short real WebM, recorded from a canvas, so the player, timeline can be driven.
  const maker = await chromium.launch();
  const page = await maker.newPage();
  const b64 = await page.evaluate(async () => {
    const canvas = document.createElement("canvas"); canvas.width = 640; canvas.height = 360;
    const g = canvas.getContext("2d"); let n = 0;
    const draw = setInterval(() => { g.fillStyle = `hsl(${(n++ * 4) % 360} 55% 38%)`; g.fillRect(0, 0, 640, 360); g.fillStyle = "#fff"; g.font = "48px sans-serif"; g.fillText(String(n), 40, 200); }, 33);
    const rec = new MediaRecorder(canvas.captureStream(30), { mimeType: "video/webm" }); const parts = [];
    rec.ondataavailable = (e) => parts.push(e.data);
    const done = new Promise((r) => (rec.onstop = r)); rec.start(); setTimeout(() => rec.stop(), 1500); await done; clearInterval(draw);
    const buf = new Uint8Array(await new Blob(parts).arrayBuffer()); let bin = ""; for (const x of buf) bin += String.fromCharCode(x); return btoa(bin);
  });
  await maker.close();
  playable = Buffer.from(b64, "base64");
}
const server = createServer(async (req, res) => {
  if (playable && req.url === "/__playable.webm") {
    const range = /bytes=(\d*)-(\d*)/.exec(req.headers.range ?? "");
    const from = range?.[1] ? Number(range[1]) : 0, to = range?.[2] ? Number(range[2]) : playable.length - 1;
    res.writeHead(range ? 206 : 200, { "content-type": "video/webm", "accept-ranges": "bytes", "content-length": to - from + 1, ...(range ? { "content-range": `bytes ${from}-${to}/${playable.length}` } : {}) });
    return res.end(playable.subarray(from, to + 1));
  }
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
if (shots) await mkdir(shots, { recursive: true });

/** These answer on the page and save no file. */
const NO_FILE = ["checksum", "archive-test"];
const allSizes = [["normal", window_.width, window_.height], ["tablet", 760, 800], ["min", window_.minWidth, window_.minHeight], ["wide", 1440, 900]];
// FILEWIRL_SIZES=tablet,min limits a run to some of them.
const sizes = allSizes.filter(([name]) => !process.env.FILEWIRL_SIZES || process.env.FILEWIRL_SIZES.split(",").includes(name));
/** Runs in the page, list open: the last file can be brought fully into view, only the list
    itself scrolls, its toolbar stays, and the main action keeps its place in the window. */
function openList() {
  const found = [];
  const panel = document.querySelector(".tw-tray.open .tw-tray-panel"), list = panel?.querySelector(".fm-scroll"), inner = panel?.querySelector(".tw-tray-inner");
  if (!list) return found;
  if (inner.scrollHeight - inner.clientHeight > 1) found.push(`the file panel hides ${inner.scrollHeight - inner.clientHeight}px outside its list`);
  list.scrollTop = list.scrollHeight;
  const box = panel.getBoundingClientRect(), view = list.getBoundingClientRect(), last = [...list.querySelectorAll(".fm-row")].at(-1)?.getBoundingClientRect(), bar = panel.querySelector(".fm-bar").getBoundingClientRect();
  if (view.bottom > box.bottom + 1) found.push("the file list runs past its panel");
  if (last && last.bottom > view.bottom + 1) found.push(`the last file is cut off by ${Math.round(last.bottom - view.bottom)}px`);
  if (bar.top < box.top - 1) found.push("the list toolbar scrolls away");
  if (view.height < 84) found.push(`the file list is only ${Math.round(view.height)}px tall`);
  const action = [...document.querySelectorAll(".tw .tool-action-bar")].find((e) => e.offsetParent)?.getBoundingClientRect();
  if (action && innerHeight > 560 && action.bottom > innerHeight + 1) found.push("the open file list pushes the main action out of the window");
  list.scrollTop = 0;
  return found;
}
// Tools that give each of several files a result of its own, in the shared workspace for files.
const perFile = ["data-convert", "archive-convert", "document-convert", "sheet-convert", "audio-convert", "video-convert", "pdf-text", "ocr", "subtitle-convert"];
const runs = '.tool-action-bar button.primary:visible, button.run:visible, .utility-actions button.choose:visible';
const problems = [];
let browser;

/** Layout faults that can be measured. */
function measure() {
  const found = [];
  if (document.documentElement.scrollWidth > innerWidth + 1) found.push(`page scrolls sideways by ${document.documentElement.scrollWidth - innerWidth}px`);
  // Settings scroll down only. A sideways bar means something in them is too wide.
  for (const el of document.querySelectorAll(".tw-panel-body, .pdf-settings"))
    if (el.clientWidth && el.scrollWidth > el.clientWidth + 1) {
      const edge = el.getBoundingClientRect().left + el.clientLeft + el.clientWidth;
      const wide = [...el.querySelectorAll("*")].find((c) => c.getBoundingClientRect().right > edge + 1);
      found.push(`settings scroll sideways by ${el.scrollWidth - el.clientWidth}px (${wide?.tagName.toLowerCase()}.${wide?.className})`);
    }
  const shown = (el) => {
    const r = el.getBoundingClientRect();
    return r.width > 1 && r.height > 1 && getComputedStyle(el).visibility !== "hidden" && !el.closest(".sr-only, [inert], dialog:not([open])");
  };
  const label = (el) => (el.getAttribute("aria-label") || el.textContent || el.getAttribute("name") || el.tagName).trim().replace(/\s+/g, " ").slice(0, 50);
  const scrollsSideways = (el) => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      if (p === document.body || p === document.documentElement) return false;
      const o = getComputedStyle(p).overflowX;
      if ((o === "auto" || o === "scroll") && p.scrollWidth > p.clientWidth) return true;
    }
    return false;
  };
  for (const el of document.querySelectorAll("main button, main input, main select, main textarea, main summary")) {
    if (!shown(el)) continue;
    const r = el.getBoundingClientRect();
    if (!scrollsSideways(el)) {
      if (r.right > innerWidth + 1 || r.left < -1) found.push(`control outside the window: ${label(el)}`);
      // Cut off by a box that cannot be scrolled to it.
      for (let p = el.parentElement; p && p.tagName !== "MAIN"; p = p.parentElement) {
        if (getComputedStyle(p).overflowX !== "hidden") continue;
        const b = p.getBoundingClientRect();
        if (r.right > b.right + 2 || r.left < b.left - 2) found.push(`control cut off inside ${p.className || p.tagName}: ${label(el)}`);
        break;
      }
    }
    // The system's own button: light in a dark theme on some systems, with the app's light text on it.
    if (el.tagName === "BUTTON" && getComputedStyle(el).borderTopStyle === "outset") found.push(`button without a style: ${label(el)}`);
    // The longest number a box takes has to be readable in it, not only today's.
    if (el.type === "number" && el.clientWidth) {
      const look = getComputedStyle(el), pen = (measure.pen ??= document.createElement("canvas").getContext("2d"));
      pen.font = `${look.fontWeight} ${look.fontSize} ${look.fontFamily}`;
      const room = el.clientWidth - parseFloat(look.paddingLeft) - parseFloat(look.paddingRight);
      const longest = Math.max(...[el.value, el.min, el.max].map((text) => pen.measureText(text).width));
      if (longest > room + 1) found.push(`a number is cut off: ${el.getAttribute("aria-label") || el.labels?.[0]?.innerText.trim()} has ${Math.round(room)}px for ${Math.ceil(longest)}px`);
    }
    if (el.tagName === "BUTTON" && el.scrollWidth > el.clientWidth + 2 && getComputedStyle(el).textOverflow !== "ellipsis" && getComputedStyle(el).overflow !== "visible")
      found.push(`clipped button text: ${label(el)}`);
  }
  // A bar drawn for controls that are not there is only an empty strip.
  for (const bar of document.querySelectorAll(".view-bar, .preview-toolbar"))
    if (shown(bar) && ![...bar.querySelectorAll("button, input, select")].some(shown)) found.push(`empty bar: ${bar.className}`);
  // One screen, one style for the name of a setting, whichever control it belongs to.
  const names = [...document.querySelectorAll(":is(.tw-panel-body, .pdf-settings) :is(.field-label, .input-row > span:first-child, label.input-row, .form-label)")].filter((el) => shown(el) && !el.closest(".disabled") && !el.querySelector(":scope > span:first-child"));
  const styles = Map.groupBy(names, (el) => { const c = getComputedStyle(el); return `${c.fontSize} ${c.fontWeight} ${c.color}`; });
  if (styles.size > 1) found.push(`setting names in ${styles.size} styles: ${[...styles].map(([style, els]) => `${style} (${els.slice(0, 3).map(label).join(", ")})`).join("; ")}`);
  // Two controls with one name look like two ways to do one thing, and cannot be told apart by ear.
  const said = new Map();
  for (const el of document.querySelectorAll("main :is(button, input, select, textarea, [role=slider], [role=combobox])")) {
    if (!shown(el) || el.type === "radio" || el.closest("[aria-hidden=true], .fm-row, .tw-tray, .image-file-context")) continue;
    const name = el.getAttribute("aria-label") || [...(el.labels ?? [])].map((l) => l.textContent.trim()).join(" ") || el.textContent.trim();
    const key = `${el.type || el.getAttribute("role")} "${name.replace(/\s+/g, " ")}"`;
    said.set(key, [...(said.get(key) ?? []), el]);
  }
  // Repeats by design sit in separate groups whose names say which one they are for.
  const group = (el) => el.closest("[role=group][aria-label], fieldset[aria-label]");
  const apart = (a, b) => group(a) && group(b) && !group(a).contains(b) && !group(b).contains(a) && group(a).getAttribute("aria-label") !== group(b).getAttribute("aria-label");
  for (const [key, els] of said) if (els.some((a, i) => els.slice(i + 1).some((b) => !apart(a, b)))) found.push(`${els.length} controls share one name: ${key.slice(0, 80)}`);
  for (const el of document.querySelectorAll('main input[type="file"]')) if (shown(el) && getComputedStyle(el).opacity !== "0") found.push("a bare browser file control");
  // The file being worked on fills its pane: one drawn small in a large empty pane has lost its room.
  for (const pane of document.querySelectorAll(".pdf-preview, .image-stage, .media-preview .stage, .combine-preview, .split-preview")) {
    if (!shown(pane)) continue;
    const room = pane.getBoundingClientRect();
    const drawn = [...pane.querySelectorAll(".pdf-page, img, canvas, video")].filter(shown).map((el) => el.getBoundingClientRect());
    // Together: some previews are made of several pictures.
    const width = Math.max(...drawn.map((r) => r.right)) - Math.min(...drawn.map((r) => r.left));
    const height = Math.max(...drawn.map((r) => r.bottom)) - Math.min(...drawn.map((r) => r.top));
    if (drawn.length && width < room.width * 0.4 && height < room.height * 0.4) found.push(`preview drawn small in ${pane.className}`);
  }
  return [...new Set(found)];
}

/** Scrolls every scrolling box, and the page, to its end. */
function toBottom() {
  for (const el of document.querySelectorAll("*")) if (el.scrollHeight > el.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(el).overflowY)) el.scrollTop = el.scrollHeight;
  window.scrollTo(0, document.documentElement.scrollHeight);
}

/** Tabs through the screen: nothing may hold focus, and each stop must be visibly marked. */
async function keyboard(page, where) {
  await page.evaluate(() => { document.activeElement?.blur(); window.scrollTo(0, 0); });
  const seen = new Set();
  let repeats = 0;
  for (let i = 0; i < 90; i++) {
    await page.keyboard.press(engine === "webkit" ? "Alt+Tab" : "Tab");
    const look = () => page.evaluate(() => {
      const el = document.activeElement;
      if (!el || el === document.body) return null;
      el.dataset.tabStop ??= String(Math.random());
      // The ring may sit on the control, its label or the box drawn around it.
      const ringed = (node) => {
        const s = getComputedStyle(node);
        return (s.outlineStyle !== "none" && parseFloat(s.outlineWidth) >= 1) || s.boxShadow !== "none";
      };
      let marked = false;
      const around = [el, el.parentElement, el.parentElement?.parentElement, el.nextElementSibling, el.nextElementSibling?.firstElementChild, ...(el.labels ?? [])].filter(Boolean);
      marked = el.type === "range" || around.some(ringed);
      const r = el.getBoundingClientRect();
      return { key: el.dataset.tabStop, marked, name: `${el.tagName.toLowerCase()} ${(el.getAttribute("aria-label") || el.textContent || el.type || "").trim().replace(/\s+/g, " ").slice(0, 40)}`, offscreen: r.bottom < 0 || r.top > innerHeight || r.right < 0 || r.left > innerWidth, inMain: !!el.closest("main") };
    });
    // WebKit scrolls to the newly focused control a moment after the key.
    if (engine === "webkit") await page.waitForTimeout(60);
    let at = await look();
    if (at?.offscreen) await within(1000, async () => !(at = await look())?.offscreen);
    if (!at) continue;
    if (seen.has(at.key)) {
      if (++repeats > 3) break;
      continue;
    }
    seen.add(at.key);
    repeats = 0;
    if (!at.marked) problems.push(`${where}: focus cannot be seen on ${at.name}`);
    if (at.offscreen) problems.push(`${where}: focus goes off screen to ${at.name}`);
  }
  if (seen.size < 5) problems.push(`${where}: only ${seen.size} tab stops (trap?)`);
}

try {
  browser = await launcher.launch({ headless: true });
  for (const [sizeName, width, height] of sizes)
    for (const theme of ["light", "dark"]) {
      const context = await browser.newContext({ viewport: { width, height }, colorScheme: theme, reducedMotion: "reduce", locale: "en-US" });
      await context.addInitScript(toolDoubles);
      // FILEWIRL_PLAYABLE=1 points every media id at a real recording served below.
      if (playable) await context.addInitScript(() => { window.__playable = () => "/__playable.webm"; });
      const page = await context.newPage();
      let errors = [];
      page.on("pageerror", (e) => errors.push(e.message));
      // The first page of a browser just started is not timed: wait until it draws.
      await page.goto(base);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))));
      for (const tool of registry.filter((t) => !only || only.includes(t.id))) {
        const where = `${tool.id} ${sizeName} ${theme}`;
        const shot = (state) => shots && page.screenshot({ path: join(shots, `${tool.id}--${sizeName}-${theme}-${engine}--${state}.png`) });
        const check = async (state, axe = true) => {
          for (const found of await page.evaluate(measure)) problems.push(`${where} ${state}: ${found}`);
          for (const m of await misnamed(page)) problems.push(`${where} ${state}: a control ${m}`);
          if (axe) for (const v of (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations) problems.push(`${where} ${state}: ${v.id} ${v.nodes.slice(0, 3).map((n) => n.target).join(" ")}`);
        };
        const open = async () => {
          await page.goto(base);
          await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
          await page.evaluate((id) => (window.__tool = id), tool.id);
          await page.keyboard.press("Control+k");
          await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
          await page.keyboard.press("Enter");
          await page.getByRole("heading", { level: 1, name: tool.title }).waitFor({ timeout: 5000 });
          await page.waitForTimeout(80);
        };
        const chooser = () => page.locator("main :is(button.choose, button.text-link):visible").filter({ hasText: /^(Choose (files|images|image|PDFs|PDF|GIF)|Use a list of lines( instead)?)$/ }).first();
        const load = async () => {
          if (tool.id === "qr-create") await page.getByLabel("Text or link").fill("https://example.com");
          if (tool.id === "barcode-create") await page.getByLabel("Text or number").fill("4006381333931");
          await chooser().click({ timeout: 4000 });
          await page.waitForTimeout(550);
        };
        try {
          errors = [];
          await open();
          await shot("empty");
          await check("empty", false);
          if (theme === "light") {
            await page.evaluate(() => (window.__native.choose = "hang"));
            await chooser().click({ timeout: 4000 });
            await page.waitForTimeout(120);
            await shot("loading");
            await open();
          }
          if (sizeName === "normal" && theme === "light") {
            await dragAndDrop(page, tool.id, where);
            await open();
          }
          await load();
          await shot("loaded");
          await check("loaded");
          // The file section opened: the same screen with the managed list.
          const toggle = page.locator("button.tw-tray-toggle:visible, button.image-file-context-toggle:visible").first();
          if (await toggle.count()) {
            const title = () => page.evaluate(() => document.querySelector(".tw-top .tw-header")?.getBoundingClientRect().height ?? 0);
            const closed = await title();
            await toggle.click(); await still(() => page.evaluate(() => [".tw-top", ".tw-top .tw-tray-panel"].map((q) => document.querySelector(q)?.getBoundingClientRect())), 260);
            await shot("expanded");
            if (Math.abs((await title()) - closed) > 1) problems.push(`${where}: the title block stretches when the file list opens`);
            const gap = await page.evaluate(() => {
              const top = document.querySelector(".tw-top.with-files")?.getBoundingClientRect(), list = document.querySelector(".tw-top .tw-tray-panel")?.getBoundingClientRect();
              return top && list ? Math.round(Math.abs(top.width - list.width)) : 0;
            });
            if (gap > 1) problems.push(`${where}: the open file list is ${gap}px narrower than the window`);
            for (const what of await page.evaluate(openList)) problems.push(`${where}: ${what}`);
            if (sizeName === "normal") await check("list open");
            // The image panel's own "Collapse" button replaces the strip toggle while it is open.
            await page.locator("button.tw-tray-toggle:visible, button.image-file-collapse:visible").first().click(); await page.waitForTimeout(260);
          }
          await page.evaluate(toBottom);
          await page.waitForTimeout(80);
          await shot("loaded-bottom");
          await check("loaded at the end", false);
          if (sizeName === "normal" && theme === "light") {
            await keyboard(page, where);
            await dismissal(page, where);
          }
          await page.evaluate(() => window.scrollTo(0, 0));
          const button = page.locator(runs).first();
          if (!(await button.count())) continue;
          if (await button.isDisabled()) {
            // What a tool still needs before it can run.
            await fill(page, tool.id);
            await page.waitForTimeout(350);
            await shot("filled");
          }
          if (await button.isDisabled()) { problems.push(`${where}: still can't be run after its settings are filled in`); continue; }
          for (const mode of theme === "light" ? ["hang", "fail", ...(perFile.includes(tool.id) ? ["partial"] : []), "ok"] : ["ok"]) {
            if (mode !== "hang" || theme === "dark") {
              await open();
              await load();
              if (await button.isDisabled()) await fill(page, tool.id);
              await page.waitForTimeout(150);
            }
            await page.evaluate((m) => (window.__native.mode = m), mode);
            // Success is reached from the keyboard alone: focus the button, press Enter.
            if (mode === "ok") await page.locator(runs).first().press("Enter", { timeout: 4000 });
            else await page.locator(runs).first().click({ timeout: 4000 });
            const confirm = page.locator("dialog[open]").getByRole("button").last();
            await page.waitForTimeout(120);
            if (await confirm.isVisible().catch(() => false)) await confirm.click();
            await page.waitForTimeout(280);
            const state = { hang: "progress", fail: "error", partial: "partial", ok: "success" }[mode];
            await shot(state);
            if (mode === "fail") {
              const message = page.getByRole("alert").filter({ hasText: "The disk is full" }).first();
              const seen = await message.evaluate((el) => { const r = el.getBoundingClientRect(); const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return el.contains(top); }, null, { timeout: 2000 }).catch(() => false);
              if (!seen) problems.push(`${where}: the failure message is not in view after running`);
              if (await page.locator(".tool-action-bar .is-done").count()) problems.push(`${where}: a failed run is shown as done`);
            }
            if (mode === "partial") {
              const named = page.getByRole("alert").filter({ hasText: "1 file could not be processed" }).filter({ hasText: "a-damaged-file" });
              const box = await named.boundingBox().catch(() => null);
              if (!box || box.y + 40 > height) problems.push(`${where}: the file that failed is not named where it can be seen at once`);
              if (!(await page.locator(".tw-outputs li").count())) problems.push(`${where}: the files that worked are not listed`);
              if (await page.locator(".tool-action-bar .is-done").count()) problems.push(`${where}: a partial result is shown as done`);
            }
            if (mode === "ok" && tool.id === "checksum") {
              const widths = new Set(await page.locator(".ck-file").evaluateAll((all) => all.map((el) => Math.round(el.getBoundingClientRect().width))));
              if (widths.size !== 1) problems.push(`${where}: the finished files are ${[...widths].join(" and ")} px wide`);
            }
            if (mode === "ok" || mode === "partial") {
              // What was saved can be opened from where the person is, at every window size.
              const look = () => (tool.id === "palette" ? page.locator("main .palette-list input:visible") : page.locator("main button:visible").filter({ hasText: /^(Open|Open PDF|Open folder|Show|Show in folder)$/ })).evaluateAll((all) => all.some((el) => { const r = el.getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight && el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)); }));
              // A slow computer draws the result later than the pause above; it has two seconds.
              let reach = await look();
              for (let i = 0; !reach && i < 20; i++) { await page.waitForTimeout(100); reach = await look(); }
              const covered = await page.evaluate(() => {
                const close = [...document.querySelectorAll("main .tw-drawer-close")].find((el) => el.checkVisibility()), c = close?.getBoundingClientRect();
                return c && [...document.querySelectorAll("main :is(.tw-settings, .pdf-settings) button")].filter((el) => el !== close && el.checkVisibility()).filter((el) => { const r = el.getBoundingClientRect(); return r.left < c.right && r.right > c.left && r.top < c.bottom && r.bottom > c.top; }).map((el) => el.textContent.trim())[0];
              });
              if (covered) problems.push(`${where}: the close button lies on “${covered}”`);
              if (!reach && !NO_FILE.includes(tool.id)) problems.push(`${where}: nothing in view opens or shows what was saved (${state}; the page says “${(await page.locator(".tool-action-bar, .utility-actions").first().innerText().catch(() => "")).replace(/\s+/g, " ").slice(0, 160)}”, panel ${await page.locator("main :is(.tw-settings, .pdf-settings)").first().getAttribute("class").catch(() => "none")})`);
            }
            await check(state, mode !== "hang" || sizeName === "normal");
            if (mode === "hang") {
              // Cancel ends every tool the same way: at once, said plainly, and ready to run again.
              await page.getByRole("button", { name: /^Cancel/ }).filter({ visible: true }).first().click({ timeout: 3000 });
              await page.waitForTimeout(280);
              await shot("stopped");
              const after = await page.evaluate(() => ({
                said: [...document.querySelectorAll("main *")].some((el) => !el.children.length && /^(Preview stopped|Stopped)\b/.test(el.textContent.trim()) && el.checkVisibility() && el.getBoundingClientRect().width > 40),
                alarmed: [...document.querySelectorAll('[role="alert"], .toast')].filter((el) => el.checkVisibility() && /cancel|stopped/i.test(el.textContent)).map((el) => el.textContent.trim().slice(0, 60)),
                done: !!document.querySelector(".tool-action-bar .is-done"),
              }));
              if (!after.said) problems.push(`${where}: nothing says the run was stopped`);
              if (after.alarmed.length) problems.push(`${where}: cancelling is shown as a failure: ${after.alarmed[0]}`);
              if (after.done) problems.push(`${where}: a stopped run is shown as done`);
              if (await page.getByRole("button", { name: /^Cancel/ }).filter({ visible: true }).count()) problems.push(`${where}: Cancel is still offered after stopping`);
              if (await page.locator(runs).first().isDisabled()) problems.push(`${where}: can't be run again after stopping`);
              await check("stopped", false);
            }
            if (mode !== "hang") {
              await page.evaluate(toBottom);
              await page.waitForTimeout(80);
              await shot(`${state}-bottom`);
            }
          }
        } catch (e) {
          problems.push(`${where}: ${e.message.split("\n").filter((l, i, all) => l.trim() && (i < 4 || i > all.length - 6)).join(" | ") + (process.env.FILEWIRL_STACK ? " @ " + String(e.stack).split("\n").find((l) => l.includes("check-tool-screens")) : "")}`);
        } finally {
          for (const e of errors) problems.push(`${where}: ${e}`);
        }
      }
      await context.close();
    }
} finally {
  await browser?.close();
  server.close();
}

/** What the native side reports while files are dragged over the window and dropped. */
async function dragAndDrop(page, id, where) {
  const kinds = await page.evaluate(() => ["pdf", "file", "image"].filter((k) => window.__native[`${k}Drop`] && window.__native.drops[k]));
  // These two take their file from the chooser only.
  if (!kinds.length) return void (["animation", "checksum", "qr-create", "barcode-create"].includes(id) || problems.push(`${where}: does not accept dropped files`));
  const kind = kinds[0];
  const send = (message) => page.evaluate(([k, m]) => window.__native.drop(k, m), [kind, message]);
  const shows = (text) => page.getByText(text).first().waitFor({ state: "visible", timeout: 2000 }).then(() => true, () => false);
  await send({ state: "hover", count: 2 });
  if (!(await shows(/^Drop (to add|2 files|it)/)) && !(await page.locator(".drop-start.hovering, .hovering, .native-drop").count())) problems.push(`${where}: nothing shows while files hover`);
  await send({ state: "leave" });
  await send({ state: "failed", message: "That folder could not be read." });
  if (!(await shows("That folder could not be read."))) problems.push(`${where}: a failed drop says nothing`);
  const files = await page.evaluate(async ([k]) => {
    if (k === "image") return { ...(await window.__TAURI_INTERNALS__.invoke("choose_images", {})), pdfs: 0 };
    const command = k === "pdf" ? "choose_pdfs" : "choose_documents";
    return { choice: await window.__TAURI_INTERNALS__.invoke(command, { extensions: window.__extensions }) };
  }, [kind]);
  await send({ state: "loading" });
  // Timed inside the page: the first paint of a full workspace can block it for
  // seconds on a slow computer, long after the file was listed, and a question
  // from outside waits for that.
  const name = (files.files ?? files.choice.files ?? files.choice.documents)[0].name;
  const took = await page.evaluate(([k, m, name]) => new Promise((done) => {
    const main = document.querySelector("main"), began = performance.now();
    const listed = () => main.textContent.includes(name);
    const seen = new MutationObserver(() => { if (listed()) { seen.disconnect(); done(performance.now() - began); } });
    seen.observe(main, { subtree: true, childList: true, characterData: true });
    setTimeout(() => { seen.disconnect(); done(listed() ? 0 : null); }, 10_000);
    window.__native.drop(k, m);
  }), [kind, { state: "accepted", ...files }, name]);
  if (took === null) problems.push(`${where}: dropped files do not appear`);
  else if (took > 2000) problems.push(`${where}: dropped files take ${Math.round(took)} ms to appear`);
}

/** Escape closes search and an open list, and focus comes back. */
async function dismissal(page, where) {
  await page.evaluate(() => window.scrollTo(0, 0));
  const list = page.locator('main [role="combobox"][aria-haspopup="listbox"]:visible:enabled').first();
  if (await list.count()) {
    await list.focus();
    await page.keyboard.press("Enter");
    if ((await list.getAttribute("aria-expanded")) !== "true") problems.push(`${where}: Enter does not open the list`);
    await page.keyboard.press("Escape");
    if ((await list.getAttribute("aria-expanded")) !== "false") problems.push(`${where}: Escape does not close the list`);
    if (!(await list.evaluate((el) => el === document.activeElement))) problems.push(`${where}: focus is lost after closing the list`);
  }
  const before = await page.evaluate(() => document.activeElement?.outerHTML.slice(0, 80));
  await page.keyboard.press("Control+k");
  const search = page.getByRole("dialog", { name: "Search Filewirl" });
  if (!(await search.isVisible())) return void problems.push(`${where}: the search shortcut opens nothing`);
  await page.keyboard.press("Escape");
  if (!(await search.waitFor({ state: "hidden", timeout: 2000 }).then(() => true, () => false))) problems.push(`${where}: Escape does not close search`);
  else if ((await page.evaluate(() => document.activeElement?.outerHTML.slice(0, 80))) !== before) problems.push(`${where}: search does not give focus back`);
}

/** The one thing a few tools ask for before they can run. */
async function fill(page, id) {
  const main = page.locator("main");
  // On a narrow window the settings are behind their button.
  const settings = main.locator(".tw-settings-open:visible");
  const drawer = !["pdf-extract", "pdf-rotate", "redact"].includes(id) && (await settings.count());
  if (drawer) { await settings.click(); await page.waitForTimeout(300); }
  await fillIn(page, main, id);
  if (drawer) { await page.keyboard.press("Escape"); await page.waitForTimeout(300); }
}

async function fillIn(page, main, id) {
  const set = async (label, value) => {
    const box = main.getByLabel(label, { exact: false }).and(page.locator("input:visible, textarea:visible")).first();
    if (await box.count()) await box.fill(value);
  };
  if (id === "qr-create") await set("Text", "https://example.com");
  if (id === "barcode-create") await set("Text", "4006381333931");
  if (id === "pdf-protect" || id === "pdf-unlock") for (const box of await main.locator('input[type="password"]:visible').all()) await box.fill("correct horse battery");
  if (id === "pdf-watermark" || id === "watermark") await set("Text", "Draft");
  if (id === "pdf-header-footer") await set("Centre", "Annual report");
  if (["pdf-sign", "pdf-redact"].includes(id)) {
    const add = main.getByRole("button", { name: /^(Date|Add in the middle of the page|Add an area to this page)$/ }).first();
    if (await add.count()) await add.click();
  }
  if (id === "pdf-fill") await set("Full name", "Alex Morgan");
  if (id === "audio-tags") await set("Title", "Morning");
  if (id === "pdf-extract") await main.getByRole("button", { name: "Select all" }).first().click();
  if (id === "pdf-rotate") {
    await main.locator(".pdf-page-card").first().hover();
    await main.getByRole("button", { name: "Rotate page 1 right" }).click();
  }
  if (id === "pdf-crop") {
    const top = main.getByRole("spinbutton", { name: /top/i }).first();
    await top.fill("10");
    await top.blur();
  }
  if (id === "redact") {
    const box = await main.locator(".image-stage, .redact-stage, .stage-frame").filter({ visible: true }).first().boundingBox();
    await page.mouse.move(box.x + box.width * 0.45, box.y + box.height * 0.45);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * 0.55, box.y + box.height * 0.6, { steps: 5 });
    await page.mouse.up();
  }
  if (id === "pdf-image-watermark") {
    const input = main.locator('input[type="file"]').first();
    if (await input.count()) await input.setInputFiles({ name: "logo.png", mimeType: "image/png", buffer: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhWpZcQAAAABJRU5ErkJggg==", "base64") });
  }
}

assert.deepEqual(problems, []);
console.log(`${registry.filter((t) => !only || only.includes(t.id)).length} tool screens are clean at ${sizes.map(([, w, h]) => `${w}×${h}`).join(" and ")} in ${engine}.`);
