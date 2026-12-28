// The Performance preference in Settings, with IPC doubles for the native side.
// Planning and processing are tested natively (cargo test); this establishes
// what the page shows and sends: three choices, the saved one selected, the
// choice sent to the backend, the hardware summary, failures, accessibility.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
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
const base = `http://127.0.0.1:${server.address().port}`;
const axe = async (page, where) => {
  const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
  assert.deepEqual(found.map((v) => v.id), [], `${where}: ${JSON.stringify(found.map((v) => v.nodes.map((n) => n.target)))}`);
};
const noOverflow = async (page, where) => assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false, `${where} overflows`);

async function open(browser, { saved = "automatic", cpus = 8, memory = 16 * 1024 ** 3, failSave = false, width = 1366, height = 768 } = {}) {
  const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
  await context.addInitScript(({ saved, cpus, memory, failSave }) => {
    localStorage.setItem("filewirl-welcomed-v1", "yes");
    let mode = saved;
    const view = () => ({ mode, workers: mode === "resource-saver" ? 1 : Math.min(cpus, 4), preview_edge: mode === "resource-saver" ? 1024 : 2048, cpus, total_memory: memory, available_memory: memory / 2 });
    window.__calls = [];
    let folder = null;
    let historyEnabled = true;
    let notifications = { completed: true, batch: true, failed: true, update: true };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
      transformCallback: () => 1,
      unregisterCallback: () => {},
      invoke: async (command, args) => {
        window.__calls.push([command, args]);
        if (command === "performance_get") return view();
        if (command === "performance_set") {
          if (failSave) throw "The setting could not be saved.";
          mode = args.mode;
          return view();
        }
        if (command === "app_version") return "0.1.0";
        if (command === "default_folder_get") return { folder, missing: null };
        if (command === "default_folder_choose") return { folder: (folder = { id: "f1", name: "Results" }), missing: null };
        if (command === "default_folder_clear") folder = null;
        if (command === "temporary_clear") return { items: 2, bytes: 3_000_000 };
        if (command === "notification_get") return { supported: true, preferences: notifications };
        if (command === "notification_set") {
          if (!args.preferences.completed) await new Promise((resolve) => { window.__finishNotification = resolve; });
          if (window.__rejectSetting) throw "Notifications could not be saved.";
          notifications = args.preferences;
          return;
        }
        if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
        if (command === "pdf_selection") return [];
        if (command === "history_list") return { enabled: historyEnabled, retention_days: 30, available: true, entries: [] };
        if (command === "history_configure") {
          if (window.__rejectSetting) throw "History could not be saved.";
          historyEnabled = args.enabled;
        }
        return null;
      },
    };
  }, { saved, cpus, memory, failSave });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(base);
  await page.waitForLoadState("networkidle");
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.getByRole("button", { name: "Performance", exact: true }).click();
  await page.getByRole("group", { name: "Performance" }).waitFor();
  return { page, context, errors };
}
const calls = (page, name) => page.evaluate((n) => window.__calls.filter(([c]) => c === n).map(([, a]) => a), name);
const radio = (page, name) => page.getByRole("radio", { name: new RegExp(name) });

let browser;
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });

  // Three choices; the saved one is selected; Automatic is the default.
  {
    const { page, context, errors } = await open(browser);
    assert.equal(await page.locator("input[name=performance-mode]").count(), 3);
    await radio(page, "Automatic").waitFor();
    assert.equal(await radio(page, "Automatic").isChecked(), true);
    assert.equal(await radio(page, "Resource saver").isChecked(), false);
    assert.equal(await radio(page, "Maximum performance").isChecked(), false);
    await page.getByText(/8 processor cores, 16 GB memory/).waitFor();
    await page.getByText(/up to 4 files at a time/).waitFor();
    await page.getByText(/identical in every mode/).waitFor();
    await noOverflow(page, "Settings 1366x768");
    await axe(page, "Settings performance");

    // Choosing sends exactly that mode and the summary follows the answer.
    await radio(page, "Resource saver").check();
    await page.getByText(/one file at a time/).waitFor();
    assert.deepEqual(await calls(page, "performance_set"), [{ mode: "resource-saver" }]);
    await radio(page, "Maximum performance").check();
    await soon(async () => (await calls(page, "performance_set")).at(-1), { mode: "max-performance" });
    await page.getByText(/up to 4 files at a time/).waitFor();
    assert.equal(await radio(page, "Maximum performance").isChecked(), true);

    // Keyboard: arrow keys move between choices.
    await radio(page, "Maximum performance").focus();
    await page.keyboard.press("ArrowUp");
    await page.getByText(/one file at a time/).waitFor();
    assert.deepEqual((await calls(page, "performance_set")).at(-1), { mode: "resource-saver" });
    // Resource saver trims decoration only; the others leave it alone.
    await radio(page, "Resource saver").check();
    await soon(() => page.evaluate(() => document.documentElement.dataset.performance), "resource-saver");
    // Engines print the same duration differently ("1e-06s" or "0.000001s").
    assert.equal(await page.evaluate(() => parseFloat(getComputedStyle(document.querySelector("button")).transitionDuration)), 0.000001);
    await radio(page, "Automatic").check();
    await soon(() => page.evaluate(() => document.documentElement.dataset.performance), "automatic");
    assert.deepEqual(errors, []);
    await context.close();
  }

  // A saved choice is shown on the next visit; a small computer reads plainly.
  {
    const { page, context } = await open(browser, { saved: "resource-saver", cpus: 2, memory: 4 * 1024 ** 3 });
    await soon(() => radio(page, "Resource saver").isChecked(), true);
    await page.getByText(/2 processor cores, 4\.0 GB memory/).waitFor();
    await context.close();
  }

  // A failed save is reported, not hidden.
  {
    const { page, context } = await open(browser, { failSave: true });
    await radio(page, "Maximum performance").check({ force: true }).catch(() => {});
    await page.getByRole("alert").getByText("The setting could not be saved.").waitFor();
    await context.close();
  }

  // The other settings: default folder, temporary files, diagnostics, reset.
  {
    const { page, context, errors } = await open(browser);
    await page.getByRole("button", { name: "Files and output", exact: true }).first().click();
    await page.getByRole("button", { name: "Choose folder…" }).click();
    await page.getByText("Studio tools start with the folder “Results”").waitFor();
    await page.getByRole("button", { name: "Beside originals" }).click();
    await page.getByText("Beside the originals, unless you choose a folder").waitFor();
    await page.getByRole("button", { name: "Advanced", exact: true }).first().click();
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    // The result is announced as a notification: what was removed, then how much.
    await page.getByText("Removed 2 temporary items", { exact: true }).waitFor();
    await page.getByText("3.0 MB", { exact: true }).waitFor();
    await page.getByRole("button", { name: "Copy", exact: true }).click();
    const report = await page.getByRole("textbox", { name: "Diagnostics text" }).inputValue();
    assert.match(report, /^Filewirl 0\.1\.0\nSystem: .*\nProcessing: automatic, 8 processors, 16 GB memory/);
    await axe(page, "Settings advanced");
    await noOverflow(page, "Settings advanced");

    await page.evaluate(() => { localStorage.setItem("filewirl-theme", "dark"); localStorage.setItem("filewirl-favourite-tools", '["convert"]'); });
    await page.getByRole("button", { name: "Reset…" }).click();
    const sent = page.waitForEvent("load");
    await page.getByRole("button", { name: "Reset", exact: true }).last().click();
    await sent;
    assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-theme")), null);
    assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-favourite-tools")), '["convert"]');
    assert.deepEqual(errors, []);
    await context.close();
  }

  {
    const { page, context, errors } = await open(browser);
    await page.getByRole("button", { name: "Wirl and startup", exact: true }).first().click();
    const completed = page.getByRole("checkbox", { name: "Processing completed" });
    const batch = page.getByRole("checkbox", { name: "Batch completed" });
    await completed.click();
    await page.waitForFunction(() => !!window.__finishNotification);
    await batch.waitFor();
    assert.equal(await batch.isDisabled(), true, "A pending save cannot overwrite other notification choices");
    await page.evaluate(() => window.__finishNotification());
    await batch.and(page.locator(":enabled")).waitFor();
    assert.equal(await completed.isChecked(), false);

    await page.evaluate(() => { window.__rejectSetting = true; });
    await completed.click();
    await page.getByRole("alert").getByText("Notifications could not be saved.").waitFor();
    assert.equal(await completed.isChecked(), false);
    await page.getByRole("button", { name: "Privacy and history", exact: true }).first().click();
    const history = page.getByRole("checkbox", { name: "Keep history", exact: true });
    await history.click();
    await page.getByRole("alert").getByText("History could not be saved.").waitFor();
    assert.equal(await history.isChecked(), true);
    assert.deepEqual(errors, []);
    await context.close();
  }

  // A small window.
  {
    const { page, context } = await open(browser, { width: 800, height: 600 });
    await noOverflow(page, "Settings 800");
    await axe(page, "Settings performance 800");
    await context.close();
  }
  console.log("Performance preference contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
