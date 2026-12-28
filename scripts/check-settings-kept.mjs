// Every choice on the Settings page is still there after Filewirl is opened again, and
// Reset settings puts each one back, leaving alone what is not a setting.
// The native side is a double that remembers what it was told; its own files are tested in Rust.
//   node scripts/check-settings-kept.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { settled, within } from "./ui-wait.mjs";

const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(import.meta.dirname, "../apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  const body = path.startsWith(web + sep) && types[extname(path)] ? await readFile(path).catch(() => null) : null;
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch();

/** The settings files, kept across reloads. */
const memory = () => {
  const native = window.__TAURI_INTERNALS__, real = native.invoke, store = "__native-settings";
  const start = {
    wirl: { supported: true, drag: "shift", login: false },
    notify: { completed: true, batch: true, failed: true, update: true },
    menu: false,
    mode: "automatic",
    history: { enabled: true, retention_days: 30, available: true, entries: [] },
  };
  const kept = () => ({ ...start, ...JSON.parse(localStorage.getItem(store) ?? "{}") });
  const keep = (key, value) => { localStorage.setItem(store, JSON.stringify({ ...kept(), [key]: value })); return value; };
  const answers = {
    wirl_settings_get: () => kept().wirl,
    wirl_settings_set: (change) => keep("wirl", { ...kept().wirl, ...change }),
    notification_get: () => ({ supported: true, preferences: kept().notify }),
    notification_set: ({ preferences }) => { keep("notify", preferences); },
    integration_status: () => ({ supported: true, enabled: kept().menu }),
    integration_set: ({ enabled }) => { keep("menu", enabled); },
    performance_get: async () => ({ ...(await real("performance_get", {})), mode: kept().mode }),
    performance_set: async ({ mode }) => ({ ...(await real("performance_get", {})), mode: keep("mode", mode) }),
    history_list: () => kept().history,
    history_configure: ({ enabled, retentionDays }) => keep("history", { ...kept().history, enabled, retention_days: retentionDays }),
  };
  native.invoke = async (command, args, ...rest) => (answers[command] ? answers[command](args) : real(command, args, ...rest));

};

const controls = "main :is(input, [role=combobox], [role=radio], [role=switch], button[aria-pressed]):visible";
const state = (page) => page.locator(controls).evaluateAll((all) => all.map((el) => [
  (el.getAttribute("aria-label") || [...(el.labels ?? [])].map((l) => l.textContent).join(" ") || el.textContent).trim().replace(/\s+/g, " ").slice(0, 50),
  String(["checkbox", "radio"].includes(el.type) ? el.checked : (el.getAttribute("aria-pressed") ?? el.getAttribute("aria-checked") ?? (el.value || el.textContent.trim()))),
]));

let kept = 0;
try {
  await Promise.all([["General", 1], ["Appearance", 3], ["Performance", 2], ["Wirl and startup", 9], ["Privacy and history", 1], ["Updates", 3]].map(async ([section, least]) => {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 1400 }, reducedMotion: "reduce" })).newPage();
    await page.addInitScript(toolDoubles);
    await page.addInitScript(memory);
    page.setDefaultTimeout(5000);
    const open = async () => {
      await page.goto(base);
      await page.getByRole("button", { name: "Settings", exact: true }).first().click();
      await page.locator("main button").filter({ hasText: new RegExp(`^\\s*${section}\\s*$`) }).first().click();
      // Its rows come with three separate answers; one that arrives now moves the switches below it.
      await settled(async () => JSON.stringify(await state(page)), 500);
    };
    await open();
    const first = await state(page);
    let changed = 0;
    for (let i = 0; i < (await page.locator(controls).count()); i++) {
      const before = await state(page), [name, value] = before[i], control = page.locator(controls).nth(i);
      const pick = await control.evaluate((el) => el.type === "radio" || el.getAttribute("role") === "radio" || el.hasAttribute("aria-pressed"));
      if (pick && value === "true") continue;
      if ((await control.getAttribute("role")) === "combobox") {
        await control.click();
        await page.locator('[role="option"]:visible:not([aria-selected="true"])').first().click();
      } else if ((await control.getAttribute("type")) === "range") await control.press("ArrowRight");
      else await control.click({ force: true });
      const was = JSON.stringify(before);
      assert.ok(await within(2000, async () => JSON.stringify(await state(page)) !== was), `${section}: "${name}" does something`);
      // It is stored a moment later: the theme, for one, asks the window first whether it is in front.
      await settled(() => page.evaluate(() => JSON.stringify(localStorage)), 400);
      const after = await state(page);
      await open();
      assert.deepEqual(await state(page), after, `${section}: "${name}" is kept`);
      changed++;
    }
    // History, what Wirl does and a support note someone turned off are not among what the question names.
    const goes = section === "Privacy and history" ? /^$/ : section === "Wirl and startup" ? /completed|failed|update/i : /^(?!Show$)/;
    const mine = '["convert"]';
    await page.evaluate((v) => { for (const k of ["catalog-view", "favourite-tools"]) localStorage.setItem(`filewirl-${k}`, v); }, mine);
    const last = await state(page);
    await page.locator("main button").filter({ hasText: /^\s*Advanced\s*$/ }).first().click();
    await page.getByRole("button", { name: "Reset…" }).click();
    const loaded = page.waitForEvent("load");
    await page.getByRole("dialog").getByRole("button", { name: "Reset", exact: true }).click();
    await loaded;
    assert.deepEqual(await page.evaluate(() => ["catalog-view", "favourite-tools"].map((k) => localStorage.getItem(`filewirl-${k}`))), [null, mine]);
    await open();
    assert.deepEqual(await state(page), last.map((now, i) => (goes.test(now[0]) ? first[i] : now)), `${section}: Reset settings puts everything back`);
    assert.ok(changed >= least, `${section}: ${changed} settings tried, expected at least ${least}`);
    kept += changed;
  }));
  console.log(`✓ Settings: ${kept} choices are still there after opening Filewirl again, and Reset settings puts them back`);
} finally {
  await browser.close();
  server.close();
}
