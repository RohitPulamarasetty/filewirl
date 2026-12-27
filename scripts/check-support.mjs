// The "buy me a coffee" note: only on an idle Home after a successful save,
// no more often than every few days, and never again once refused.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import { soon } from "./ui-wait.mjs";
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(import.meta.dirname, "../apps/studio/dist"));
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
const DAY = 86_400_000;
let browser;
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });
  const open = async ({ state, saved = true, theme = "light" }) => {
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, colorScheme: theme, reducedMotion: "reduce" });
    await context.addInitScript(({ state, saved }) => {
      localStorage.setItem("filewirl-welcomed-v1", "yes");
      if (state && !sessionStorage.getItem("seeded")) localStorage.setItem("filewirl-support-v1", JSON.stringify(state));
      sessionStorage.setItem("seeded", "yes");
      window.__calls = [];
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
        transformCallback: () => 1, unregisterCallback: () => {},
        invoke: async (command, args) => {
          window.__calls.push(command === "open_support_page" ? `support:${args.place}` : command);
          if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
          if (command === "history_list") return { enabled: true, retention_days: 30, available: true, entries: saved ? [{ id: "h", at_ms: Date.now() - 1000, operation: "compress", title: "Compress images", files: 1, failed: 0, cancelled: false, input_formats: ["png"], output_formats: ["png"], input_bytes: 2, output_bytes: 1, folder: null, outputs: [], settings: null }] : [] };
          if (command.endsWith("_selection")) return [];
          return null;
        },
      };
    }, { state, saved });
    const page = await context.newPage();
    await page.goto(base);
    await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
    await page.waitForTimeout(500);
    return { context, page, note: page.getByRole("complementary", { name: "Support Filewirl" }) };
  };
  const due = { next: 1 };
  let t = await open({});
  assert.equal(await t.note.count(), 0, "asked on the first visit");
  assert.ok((await t.page.evaluate(() => JSON.parse(localStorage.getItem("filewirl-support-v1")).next)) > Date.now() + DAY);
  await t.context.close();

  t = await open({ state: due, saved: false });
  assert.equal(await t.note.count(), 0, "asked before anything was saved");
  await t.context.close();

  for (const theme of ["light", "dark"]) {
    t = await open({ state: due, theme });
    await t.note.waitFor();
    const found = (await new AxeBuilder({ page: t.page }).include(".support-note").withTags(["wcag2a", "wcag2aa"]).analyze()).violations;
    assert.deepEqual(found.map((v) => v.id), [], theme);
    await t.page.reload();
    await t.page.waitForTimeout(800);
    assert.equal(await t.note.count(), 0, "asked twice within three days");
    await t.context.close();
  }
  for (const [button, check] of [["Not now", (s) => s.next > Date.now() + 2 * DAY], ["Don’t show again", (s) => s.never === true], ["Buy me a coffee", (s) => s.next > Date.now() + 80 * DAY], ["GitHub Sponsors", (s) => s.next > Date.now() + 80 * DAY]]) {
    t = await open({ state: due });
    await t.note.getByRole("button", { name: button }).click();
    await t.note.waitFor({ state: "detached" });
    assert.ok(check(await t.page.evaluate(() => JSON.parse(localStorage.getItem("filewirl-support-v1")))), button);
    const place = { "Buy me a coffee": "coffee", "GitHub Sponsors": "sponsors" }[button];
    await soon(() => t.page.evaluate(() => window.__calls.filter((c) => c.startsWith("support:"))), place ? [`support:${place}`] : []);
    await t.context.close();
  }
  // Settings and About offer both links, and the note's choice can be changed back.
  for (const theme of ["light", "dark"]) {
    t = await open({ state: { never: true }, theme });
    await t.page.getByRole("button", { name: "Settings", exact: true }).click();
    const panel = t.page.locator("#pref-general-panel");
    await panel.getByRole("button", { name: "Buy me a coffee" }).click();
    await panel.getByRole("button", { name: "GitHub Sponsors" }).click();
    const box = panel.getByRole("checkbox", { name: "Show", exact: true });
    assert.equal(await box.isChecked(), false, "Settings ignores the refusal");
    await box.check();
    assert.ok((await t.page.evaluate(() => JSON.parse(localStorage.getItem("filewirl-support-v1")).next)) > Date.now() + 2 * DAY);
    await box.uncheck();
    assert.equal(await t.page.evaluate(() => JSON.parse(localStorage.getItem("filewirl-support-v1")).never), true);
    const found = (await new AxeBuilder({ page: t.page }).include("#pref-general-panel").withTags(["wcag2a", "wcag2aa"]).analyze()).violations;
    assert.deepEqual(found.map((v) => v.id), [], `settings ${theme}`);
    if (process.env.SHOTS) await t.page.screenshot({ path: `${process.env.SHOTS}/settings-${theme}.png` });
    await t.page.getByRole("button", { name: "About Filewirl" }).click();
    const about = t.page.getByRole("dialog");
    await about.getByRole("button", { name: "Buy me a coffee" }).click();
    await about.getByRole("button", { name: "GitHub Sponsors" }).click();
    if (process.env.SHOTS) await t.page.screenshot({ path: `${process.env.SHOTS}/about-${theme}.png` });
    await soon(() => t.page.evaluate(() => window.__calls.filter((c) => c.startsWith("support:"))), ["support:coffee", "support:sponsors", "support:coffee", "support:sponsors"]);
    await t.context.close();
  }
  console.log("Support note contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
