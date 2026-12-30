// Leaving a tool and coming back, on every tool, as a person does it: every setting is changed,
// another page is opened, and the tool is returned to in each way there is. The settings, the
// files and what was put on the page must be as they were left. A password is the exception: it is
// forgotten once the tool is left for another tool or the list of tools, and has to be typed again.
//
//   node scripts/check-visits.mjs
//   FILEWIRL_ONLY=pdf-sign,compress FILEWIRL_PART=1/2 node scripts/check-visits.mjs
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { change, describe, fields, openTool, views } from "./tool-page.mjs";
import { settled, within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const only = process.env.FILEWIRL_ONLY?.split(",");
const [part, parts] = (process.env.FILEWIRL_PART ?? "1/1").split("/").map(Number);
const all = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const tools = all.filter((t) => !only || only.includes(t.id)).filter((_, i) => i % parts === part - 1);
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
const problems = [];
let changed = 0, visits = 0;

/** Shows a result, not a setting, or is worked out again on each visit. */
const shows = /^Colour \d+ hex$|^Inspect version|^SHA-256 for/;
const switcher = /^[\w ]+ tool$/;
/** Every control with its value, the files, and what lies on the page. */
const look = (page) => page.evaluate(({ views, source, shows, switcher }) => {
  const describe = new Function(`return ${source}`)(), skip = new RegExp(views, "i"), results = new RegExp(shows), leads = new RegExp(switcher), seen = {};
  const put = (name, value) => { let key = name; for (let n = 2; key in seen; n++) key = `${name} ${n}`; seen[key] = value; };
  for (const el of document.querySelectorAll('main :is(input:not([type="file"]), select, textarea, [role="combobox"], [role="tab"], button[aria-pressed])')) {
    if (!el.checkVisibility() || el.closest(".tw-tray, .file-tray")) continue;
    const d = describe(el);
    if (d.view || skip.test(d.name) || leads.test(d.name) || results.test(d.set) || results.test(d.name)) continue;
    if (d.kind === "button" && !el.closest(".tw-settings, .tw-panel, .pdf-settings")) continue;
    const value = d.kind === "checkbox" || d.kind === "radio" ? el.checked : d.kind === "list" ? el.textContent.trim().replace(/\s+/g, " ") : d.kind === "button" ? el.getAttribute("aria-pressed") ?? el.getAttribute("aria-selected") : el.value;
    put(`${d.kind} "${[d.set, d.name || el.textContent.trim().slice(0, 40)].filter(Boolean).join(" / ")}"`, String(value));
  }
  const count = (what, selector) => put(what, String([...document.querySelectorAll(`main ${selector}`)].filter((e) => e.checkVisibility()).length));
  count("things on the page", ".stage-box");
  count("files", ".tw-tray li, .file-tray li");
  return seen;
}, { views: views.source, source: describe.toString(), shows: shows.source, switcher: switcher.source });
const apart = (a, b) => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((k) => a[k] !== b[k]).map((k) => `${k} is ${b[k] ?? "gone"}, was ${a[k] ?? "not there"}`);

try {
  const waiting = [...tools];
  await Promise.all(Array.from({ length: Number(process.env.FILEWIRL_WORKERS ?? 4) }, async () => {
    const context = await browser.newContext({ viewport: { width: 1280, height: 860 }, reducedMotion: "reduce", locale: "en-US" });
    await context.addInitScript(toolDoubles);
    const page = await context.newPage(), thrown = [];
    page.on("pageerror", (e) => thrown.push(e.message));
    page.setDefaultTimeout(5000);
    const find = async (tool) => {
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
      await page.keyboard.press("Enter");
    };
    const side = (name) => page.locator("nav, aside").getByRole("button", { name, exact: true }).first().click();
    const back = () => page.getByRole("button", { name: /^(Go )?back$/i }).filter({ visible: true }).first().click();
    for (let tool; (tool = waiting.shift()); ) {
      const bad = (what) => problems.push(`${tool.id}: ${what}`);
      const arrived = () => page.getByRole("heading", { level: 1, name: tool.title }).waitFor();
      try {
        thrown.length = 0;
        await openTool(page, base, tool);
        const unfold = async () => { for (const closed of await page.locator("main details:not([open]) > summary:visible").all()) await closed.click({ timeout: 800 }).catch(() => {}); };
        const steady = async () => { let last = ""; await within(3000, async () => { await unfold(); const now = JSON.stringify(await look(page)); const same = now === last; last = now; await page.waitForTimeout(80); return same; }); return JSON.parse(await settled(async () => JSON.stringify(await look(page)), 450, 4000)); };
        await steady();
        const told = new Set();
        for (let round = 0; round < 70; round++) {
          let next = null;
          for (const el of await page.locator(fields).elementHandles()) {
            const d = await el.evaluate(describe).catch(() => null);
            if (!d || d.off || d.view || views.test(d.name) || switcher.test(d.name) || shows.test(d.set) || (d.kind === "radio" && d.on)) continue;
            const key = [d.kind, d.set, d.kind === "radio" ? "" : d.name.replace(/\d+/g, "#")].join("|");
            if (told.has(key)) continue;
            told.add(key); next = [el, d]; break;
          }
          if (!next) break;
          await change(page, ...next).catch(() => "gone");
        }
        changed += told.size;
        const left = await steady();
        const other = all.find((t) => t.group === tool.group && t.category === tool.category && t.id !== tool.id) ?? all.find((t) => t.category === tool.category && t.id !== tool.id) ?? all.find((t) => t.id !== tool.id);
        const ways = {
          "Settings and Back": async () => { await side("Settings"); await back(); },
          "Settings and search": async () => { await side("Settings"); await find(tool); },
          "History, Home and search": async () => { await side("History"); await side("Home"); await find(tool); },
          "Settings and the sidebar": async () => {
            await side("Settings");
            await page.locator("nav button, aside button").filter({ hasText: new RegExp(`^\\s*${{ images: "Images", pdf: "PDF", documents: "Documents", presentations: "Presentations", spreadsheets: "Spreadsheets", data: "Data and text", archives: "Archives", audio: "Audio", video: "Video", utilities: "File utilities" }[tool.category]}`) }).first().click();
            if (await page.getByRole("heading", { level: 1, name: tool.title }).isVisible().catch(() => false)) return;
            await page.locator("main button:visible").filter({ hasText: tool.title }).first().click();
          },
          [`${other.title} and back by search`]: async () => { await find(other); await page.getByRole("heading", { level: 1, name: other.title }).waitFor(); await find(tool); },
          [`${other.title} and Back`]: async () => { await find(other); await page.getByRole("heading", { level: 1, name: other.title }).waitFor(); await back(); },
        };
        for (const [name, go] of Object.entries(ways)) {
          visits++;
          try {
            await go();
            await arrived();
            const secret = /sidebar|and back|and Back/.test(name) && name !== "Settings and Back" ? /^password/ : /^$/;
            let lost = apart(left, await steady());
            await within(2000, async () => !(lost = apart(left, await look(page)).filter((l) => !secret.test(l))).length);
            if (lost.length) bad(`${name}: ${lost.length} changed: ${lost.slice(0, 3).join("; ")}`);
            if (lost.length && !process.env.FILEWIRL_ALL_WAYS) break;
          } catch (e) { if (thrown.length) bad(thrown[0]); bad(`${name}: ${e.message.split("\n").slice(0, 2).join(" ")}`); break; }
        }
      } catch (e) { if (thrown.length) bad(thrown[0]); if (!visits) waiting.length = 0; bad(e.message.split("\n").slice(0, 2).join(" ")); }
    }
  }));
} finally { await browser.close(); server.close(); }
if (problems.length) { console.error(problems.sort().join("\n")); console.error(`${problems.length} problems; ${visits} visits.`); process.exit(1); }
console.log(`✓ Visits: ${tools.length} tools, ${changed} settings changed, ${visits} visits to other pages, everything as it was left`);
