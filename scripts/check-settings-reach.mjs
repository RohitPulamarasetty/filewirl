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
import { change, describe, difference, doors, fields, idle, needsWork, openTool, PATIENCE, press, runs, views } from "./tool-page.mjs";
import { within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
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
        const load = () => openTool(page, base, tool);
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
