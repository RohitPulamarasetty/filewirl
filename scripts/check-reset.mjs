// Reset, on every tool, as a person uses it: every setting is changed, Reset is pressed
// with the mouse, and both what the settings show and what the engine is asked for must
// be what the tool opened with. The files stay. It is pressed before a run, after a run
// that worked, one that failed and one that was cancelled, twice over, and after a look
// at another tool.
//
//   node scripts/check-reset.mjs
//   FILEWIRL_ONLY=convert,checksum FILEWIRL_PART=1/2 node scripts/check-reset.mjs
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { change, describe, difference, fields, giveWork, needsWork, openTool, PATIENCE, press, runs, views } from "./tool-page.mjs";
import { within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const only = process.env.FILEWIRL_ONLY?.split(",");
const [part, parts] = (process.env.FILEWIRL_PART ?? "1/1").split("/").map(Number);
const tools = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"))
  .filter((t) => !only || only.includes(t.id))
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
// The size the window opens at; FILEWIRL_SIZE asks for another.
const [width, height] = (process.env.FILEWIRL_SIZE ?? "1160x752").split("x").map(Number), size = { width, height };
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "chromium" ? chromium : webkit).launch();
const problems = [], without = [];
let changed = 0, pressed = 0, switched = 0;

/** What a person sees of the settings: each control with its value, and any complaint. */
const look = (page) => page.evaluate(({ views, source, results, later }) => {
  const describe = new Function(`return ${source}`)(), skip = new RegExp(views, "i"), shows = new RegExp(results), waits = new RegExp(later), seen = {};
  for (const el of document.querySelectorAll('main :is(input:not([type="file"]), select, textarea, [role="combobox"], [role="tab"], button[aria-pressed])')) {
    if (!el.checkVisibility() || el.closest(".tw-tray, .file-tray")) continue;
    const d = describe(el);
    if (d.view || skip.test(d.name) || shows.test(`${d.set}`) || shows.test(d.name) || (d.kind === "button" && !el.closest(".tw-settings, .tw-panel, .pdf-settings"))) continue;
    const name = [d.set, d.name || el.textContent.trim().replace(/\s+/g, " ").slice(0, 40)].filter(Boolean).join(" / ");
    const value = d.kind === "checkbox" || d.kind === "radio" ? el.checked : d.kind === "list" ? el.textContent.trim().replace(/\s+/g, " ") : d.kind === "button" ? el.getAttribute("aria-pressed") ?? el.getAttribute("aria-selected") : el.value;
    let key = `${d.kind} "${name}"`;
    for (let n = 2; key in seen; n++) key = `${d.kind} "${name}" ${n}`;
    seen[key] = `${value}${d.off && !waits.test(d.name) ? " (off)" : ""}`;
  }
  return seen;
}, { views: views.source, source: describe.toString(), results: shows.source, later: waits.source });
const apart = (a, b) => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((k) => a[k] !== b[k]).map((k) => `${k} is ${b[k] ?? "gone"}, was ${a[k] ?? "not there"}`);
/** Leads to another tool: not a setting of this one. */
const switcher = /^[\w ]+ tool$/;
/** Can be filled in once there is a result to compare it with. */
const waits = /^Expected checksum$/;
/** Shows a result, not a setting. */
const shows = /^Colour \d+ hex$|^Inspect version|^SHA-256 for/;

try {
  const waiting = [...tools];
  await Promise.all(Array.from({ length: Number(process.env.FILEWIRL_WORKERS ?? 4) }, async () => {
    const context = await browser.newContext({ viewport: size, reducedMotion: "reduce", locale: "en-US" });
    await context.addInitScript(toolDoubles);
    await context.addInitScript(() => {
      window.__jobs = [];
      const real = window.__TAURI_INTERNALS__.invoke;
      window.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (args?.progress && !args?.options?.preview && command !== "preview_edits") {
          const { progress, ...rest } = args;
          window.__jobs.push(command + JSON.stringify(rest));
          if (window.__end === "ok") return real(command, args);
          if (window.__end === "cancel") return new Promise((_, no) => (window.__stop = () => no({ code: "cancelled", message: "Cancelled" })));
          throw "Stopped by the test.";
        }
        if (command === "cancel_job" && window.__stop) { window.__stop(); window.__stop = null; return null; }
        return real(command, args);
      };
    });
    const page = await context.newPage();
    page.setDefaultTimeout(5000);
    for (let tool; (tool = waiting.shift()); ) {
      const label = `${tool.id}${tool.open ? " (open formats)" : ""}`, bad = (what) => problems.push(`${label}: ${what}`);
      try {
        const words = needsWork.has(tool.id);
        await openTool(page, base, tool, !words);
        const reset = () => page.locator("main").getByRole("button", { name: "Reset", exact: true }).filter({ visible: true }).first();
        const unfold = async () => { for (const closed of await page.locator("main details:not([open]) > summary:visible").all()) await closed.click({ timeout: 800 }).catch(() => {}); };
        const steady = async () => { let last = ""; await within(3000, async () => { await unfold(); const now = JSON.stringify(await look(page)); const same = now === last; last = now; await page.waitForTimeout(80); return same; }); };
        const files = () => page.evaluate(() => { const said = document.querySelector("main .tw-tray, main .file-tray")?.innerText ?? ""; return (said.match(/\d+ (files?|images?)/) ?? said.match(/[\w-]+\.[a-z]{2,4}/i))?.[0] ?? ""; });
        const done = () => page.evaluate(() => !document.querySelector(".tool-action-bar.is-busy"));
        /** Runs the tool to the end asked for, and leaves the page as the run left it. */
        const run = async (end) => {
          const button = page.locator(runs).first();
          if (!(await within(1500, () => button.isEnabled().catch(() => false)))) return null;
          await page.evaluate((how) => { window.__end = how; window.__jobs.length = 0; }, end);
          await button.click({ timeout: PATIENCE });
          await within(2500, async () => {
            if (await page.evaluate(() => window.__jobs.length)) return true;
            const confirm = page.locator("dialog[open]").getByRole("button").last();
            if (await confirm.isVisible().catch(() => false)) await confirm.click().catch(() => {});
            return false;
          });
          const job = await page.evaluate(() => window.__jobs.join("\n"));
          if (end === "cancel" && job) {
            await page.getByRole("button", { name: /^(Cancel|Stop)/ }).filter({ visible: true }).last().click();
            await within(3000, () => page.evaluate(() => !window.__stop));
          }
          await within(PATIENCE, done);
          return job || null;
        };
        await steady();
        const opened = await look(page), tray = await files();
        if (!(await reset().count())) { without.push(label); continue; }
        if (words) { await giveWork(page, tool); await steady(); }
        const first = await run("fail");
        await steady();

        /** Changes each setting once, those another one brings out too, and leaves the keyboard in the last box.
         *  Answers with what every setting said before it was touched. */
        const disturb = async () => {
          const before = {}, told = new Set(); let last = null;
          for (let round = 0; round < 70; round++) {
            let next = null;
            for (const el of await page.locator(fields).elementHandles()) {
              const d = await el.evaluate(describe).catch(() => null);
              if (!d || d.off || d.view || views.test(d.name) || switcher.test(d.name) || shows.test(d.set) || (d.kind === "radio" && d.on)) continue;
              const key = [d.kind, d.set, d.kind === "radio" ? "" : d.name.replace(/\d+/g, "#")].join("|");
              if (told.has(key)) continue;
              told.add(key); next = [el, d, key]; break;
            }
            if (!next) break;
            const [el, d, key] = next;
            before[key] = d.kind === "checkbox" ? d.on : d.kind === "radio" ? "" : d.kind === "list" ? (await el.textContent()).trim() : d.value;
            const result = await change(page, el, d).catch(() => "gone");
            if (["text", "number"].includes(d.kind) && result !== "gone") last = el;
          }
          await last?.focus().catch(() => {});
          return before;
        };
        const restored = async (when) => {
          // Originals that were renamed are let go of; their new names are chosen to go on.
          if (tool.id === "batch-rename" && !(await files())) await page.locator("main button.choose:visible").first().click().then(steady);
          const button = reset();
          if (!(await within(1500, () => button.count()))) return bad(`${when}: there is no Reset`);
          if (!(await within(1500, () => button.isEnabled()))) return bad(`${when}: Reset is off`);
          const box = await button.boundingBox();
          if (box.y < 0 || box.y + box.height > height) return bad(`${when}: Reset is scrolled out of sight`);
          // A real press, so anything lying over the button gets it instead.
          await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
          await page.mouse.down(); await page.waitForTimeout(30); await page.mouse.up();
          pressed++;
          if (!(await within(1000, () => page.getByText("Back to defaults", { exact: true }).filter({ visible: true }).count()))) bad(`${when}: nothing says it worked`);
          let left = [];
          if (!(await within(2500, async () => { await unfold(); left = apart(opened, await look(page)); return !left.length; }))) bad(`${when}: ${left.length} left: ${left.slice(0, 4).join("; ")}`);
          if ((await files()) !== tray) bad(`${when}: the files changed from "${tray}" to "${await files()}"`);
          if (await page.locator("main [aria-invalid=true]:visible").count() && !words) bad(`${when}: a setting is still marked wrong`);
        };
        const same = async (when) => {
          if (words) { await giveWork(page, tool); await steady(); }
          const now = await run("fail");
          await steady();
          if (first && now !== first) bad(`${when}, the engine is asked for something else (${now ? difference(first, now) : "it can't run"})`);
        };
        const start = await disturb(), count = Object.keys(start).length; changed += count;
        await steady();
        if (count && !apart(opened, await look(page)).length) bad("changing the settings changed nothing on screen");
        await restored("before a run");
        await same("after Reset");
        for (const end of process.env.FILEWIRL_QUICK ? [] : ["fail", "cancel", "ok"]) {
          if (words) await restored("before giving it work again").then(() => giveWork(page, tool));
          const again = await disturb(), kept = Object.keys(start).filter((k) => k in again && String(again[k]) !== String(start[k]) && !words);
          if (kept.length) bad(`Reset left behind ${kept.slice(0, 4).map((k) => `${k}: "${again[k]}", was "${start[k]}"`).join("; ")}`);
          const ran = await run(end);
          await restored({ fail: "after a failure", cancel: "after cancelling", ok: "after a result" }[end] + (ran ? "" : " (it could not run)"));
        }
        // To another tool of the same kind and back.
        if (!process.env.FILEWIRL_QUICK) {
          await disturb();
          const other = tools.find((t) => t.group === tool.group && t.id !== tool.id && !t.open) ?? tools.find((t) => t.id !== tool.id);
          for (const to of other ? [other, tool] : []) {
            await page.keyboard.press("Control+k");
            await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(to.title);
            await page.keyboard.press("Enter");
            await page.getByRole("heading", { level: 1, name: to.title }).waitFor();
          }
          await steady();
          if ((await files()) === tray && (await reset().count())) { await restored("after another tool"); switched++; }
        }
        await restored("a second time");
      } catch (e) { bad(e.message.split("\n").slice(0, 2).join(" ")); }
    }
  }));
} finally { await browser.close(); server.close(); }
if (problems.length) { console.error(problems.sort().join("\n")); console.error(`${problems.length} problems; ${pressed} presses.`); process.exit(1); }
console.log(`✓ Reset: ${tools.length - without.length} tools, ${changed} settings changed, ${pressed} presses, ${switched} of them after another tool; without one: ${without.join(", ") || "none"}`);
