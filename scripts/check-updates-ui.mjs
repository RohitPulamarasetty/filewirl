// First-launch welcome and the update experience, with IPC doubles for the
// native side. Signature checking, downloads and the install swap are tested
// natively (cargo test); these checks establish what the page does with each
// native answer: preference persistence, check, download, restart, failures.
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

/** The newest real release notes: what people see under What’s new. */
const VERSION = (await readFile(resolve(import.meta.dirname, "../VERSION"), "utf8")).trim();
const NOTES = await readFile(resolve(import.meta.dirname, `../docs/release-notes-${VERSION}.md`), "utf8");

/** One page with the native side answering as `scenario` says. */
async function open(browser, { welcomed, mode, scenario = {}, width = 1280 }) {
  const context = await browser.newContext({ viewport: { width, height: width < 600 ? 820 : 900 }, reducedMotion: "reduce" });
  await context.addInitScript(({ welcomed, mode, scenario, NOTES }) => {
    // Only the first load of a page seeds storage; reloads keep what the app saved.
    if (!sessionStorage.getItem("seeded")) {
      sessionStorage.setItem("seeded", "1");
      if (welcomed) localStorage.setItem("filewirl-welcomed-v1", "yes");
      if (mode) localStorage.setItem("filewirl-update-mode", mode);
    }
    const release = { tag: "v0.2.0", name: "Filewirl 0.2.0", published: "2026-12-20", prerelease: false, notes: NOTES, installer: { name: "Filewirl-0.2.0.dmg", bytes: 41_200_000 } };
    let staged = scenario.staged ?? null;
    window.__calls = [];
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "studio" }, currentWebview: { label: "studio" } },
      transformCallback: () => 1,
      unregisterCallback: () => {},
      invoke: async (command, args) => {
        window.__calls.push([command, args]);
        if (command === "app_version") return "0.1.0";
        if (command === "update_status") return staged;
        if (command === "check_for_updates") {
          if (scenario.checkError) throw scenario.checkError;
          return { current: "0.1.0", newer: !scenario.upToDate, latest: release, installable: !!scenario.installable, managed: !!scenario.managed, blocker: scenario.installable ? "" : scenario.managed ? "This copy was installed by your system’s package manager, so update it there." : "This build can’t verify updates yet." };
        }
        if (command === "update_progress") return scenario.slowDownload ? { received: 10_485_760, total: 41_943_040 } : null;
        if (command === "cancel_download") { window.__cancel?.(); return null; }
        if (command === "download_update") {
          if (scenario.cancellable && window.__calls.filter(([c]) => c === "download_update").length === 1)
            await new Promise((_, reject) => { window.__cancel = () => reject("Download cancelled. Nothing was changed."); });
          if (scenario.slowDownload) await new Promise((r) => setTimeout(r, 1500));
          if (scenario.downloadError) throw scenario.downloadError;
          staged = { version: "0.2.0", install_on_quit: args.installOnQuit, replaces_app: true };
          return staged;
        }
        if (command === "set_install_on_quit") { staged = { ...staged, install_on_quit: args.enabled }; return null; }
        if (command === "discard_update") { staged = null; return null; }
        if (command === "subscribe_image_drop") return null;
        if (command === "selection") return { files: [], smoke: false, checksum: false, host_settings: true };
        if (command === "pdf_selection") return [];
        if (command === "history_list") return { enabled: true, retention_days: 30, available: true, entries: [] };
        return null;
      },
    };
  }, { welcomed, mode, scenario, NOTES });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(base);
  await page.waitForLoadState("networkidle");
  return { page, context, errors };
}
const calls = (page, name) => page.evaluate((n) => window.__calls.filter(([c]) => c === n).map(([, a]) => a), name);
const pane = (page) => page.getByRole("region", { name: "Studio settings" });
/** The sidebar names the build the host reports, so a pre-release is not shown as the release. */
const sidebarVersion = (page) => page.locator(".rail-version").getByText("Version 0.1.0", { exact: true }).waitFor({ state: "attached", timeout: 3000 });
const settings = async (page) => {
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.getByRole("button", { name: "Updates", exact: true }).click();
  await page.getByRole("heading", { name: "Updates", exact: true }).waitFor();
};

let browser;
try {
  browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch({ headless: true });

  // ── First launch: shown once, skippable, accessible ──────────────────────
  for (const width of [1280, 390]) {
    const { page, context, errors } = await open(browser, { welcomed: false, width });
    const welcome = page.getByRole("dialog", { name: "Welcome to Filewirl" });
    await welcome.waitFor();
    for (const text of [/What it does/, /Private by design/, /Where results go/, /Opening files/]) await welcome.getByText(text).waitFor();
    await noOverflow(page, `Welcome ${width}`);
    // The title stands beside the logo, and nothing stretches the rows apart in a tall window.
    const at = async (part) => (await welcome.locator(part).boundingBox());
    const [logo, heading, points, option] = [await at("header img"), await at("header div"), await at("ol"), await at("label")];
    assert(Math.abs(logo.y + logo.height / 2 - heading.y - heading.height / 2) <= 2, `Welcome ${width}: the title is not level with the logo`);
    assert(points.y - Math.max(logo.y + logo.height, heading.y + heading.height) <= 32 && option.y - points.y - points.height <= 32, `Welcome ${width}: loose spacing`);
    await axe(page, `Welcome ${width}`);
    if (width === 1280) {
      assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-update-mode")), null, "no preference is stored before a choice");
      await page.keyboard.press("Escape");
      await welcome.waitFor({ state: "hidden" });
      await page.reload();
      await page.waitForLoadState("networkidle");
      assert.equal(await page.getByRole("dialog", { name: "Welcome to Filewirl" }).count(), 0, "a skipped welcome is not shown again");
      assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-update-mode")), null, "skipping changes no preference");
      // Re-openable from Settings.
      await sidebarVersion(page);
      await settings(page);
      await page.getByRole("button", { name: "Advanced", exact: true }).first().click();
      await page.getByRole("button", { name: "Show welcome", exact: true }).click();
      await welcome.waitFor();
      await page.getByRole("button", { name: "Get started", exact: true }).click();
      await welcome.waitFor({ state: "hidden" });
    }
    assert.deepEqual(errors, []);
    await context.close();
  }
  {
    const { page, context } = await open(browser, { welcomed: false });
    const welcome = page.getByRole("dialog", { name: "Welcome to Filewirl" });
    const box = welcome.getByRole("checkbox", { name: /Tell me when a new version is out/ });
    assert.equal(await box.isChecked(), true, "update notices are on by default");
    await welcome.getByRole("button", { name: "Get started", exact: true }).click();
    assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-update-mode")), "notify");
    await context.close();
  }

  {
    const { page, context } = await open(browser, { welcomed: false });
    const welcome = page.getByRole("dialog", { name: "Welcome to Filewirl" });
    await welcome.getByRole("checkbox", { name: /Tell me when a new version is out/ }).uncheck();
    await welcome.getByRole("button", { name: "Get started", exact: true }).click();
    assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-update-mode")), "off", "unticking turns checks off");
    await context.close();
  }

  // ── Settings: preference persists across restarts ────────────────────────
  {
    const { page, context, errors } = await open(browser, { welcomed: true });
    await settings(page);
    const group = pane(page).getByRole("group", { name: "Automatic updates" });
    assert.equal(await group.getByRole("radio", { name: /^Tell me/ }).isChecked(), true, "on by default");
    await group.getByRole("radio", { name: /^Download automatically/ }).check();
    assert.equal(await page.evaluate(() => localStorage.getItem("filewirl-update-mode")), "auto");
    await page.reload();
    await page.waitForLoadState("networkidle");
    await settings(page);
    assert.equal(await pane(page).getByRole("group", { name: "Automatic updates" }).getByRole("radio", { name: /^Download automatically/ }).isChecked(), true);
    await noOverflow(page, "Settings");
    await axe(page, "Settings");
    assert.deepEqual(errors, []);
    await context.close();
  }

  // ── Installable update: check, download, verify, restart ─────────────────
  {
    const { page, context } = await open(browser, { welcomed: true, mode: "off", scenario: { installable: true } });
    await settings(page);
    assert.equal((await calls(page, "check_for_updates")).length, 0, "nothing is requested while updates are off");
    await pane(page).getByRole("button", { name: "Check for updates", exact: true }).click();
    await pane(page).getByText("Filewirl 0.2.0 is available").waitFor();
    const notes = pane(page).locator(".about-notes");
    await notes.locator("summary").click();
    await notes.getByRole("heading", { name: "Fixed", exact: true }).waitFor();
    assert.ok((await notes.getByRole("listitem").count()) > 3, "the notes have no list");
    const shown = await notes.innerText();
    assert.ok(!/\*\*|##|<!--|\]\(|\||Download|sha256/i.test(shown), `raw text in the notes: ${shown}`);
    if (process.env.SHOT) await notes.screenshot({ path: process.env.SHOT });
    await notes.locator("summary").click();
    await pane(page).getByRole("button", { name: "Download update", exact: true }).click();
    await pane(page).getByText("Version 0.2.0 is downloaded and verified.").waitFor();
    await soon(() => calls(page, "download_update"), [{ installOnQuit: false }]);
    await pane(page).getByRole("checkbox", { name: "Install when I quit" }).check();
    await soon(() => calls(page, "set_install_on_quit"), [{ enabled: true }]);
    await axe(page, "Settings with a ready update");
    await pane(page).getByRole("button", { name: "Restart to update", exact: true }).click();
    await soon(async () => (await calls(page, "install_update")).length, 1);
    await context.close();
  }
  // A ready update from an earlier run is shown at launch, and can be discarded.
  {
    const staged = { version: "0.2.0", install_on_quit: true, replaces_app: true };
    const { page, context } = await open(browser, { welcomed: true, scenario: { staged } });
    await settings(page);
    await pane(page).getByText("Version 0.2.0 is downloaded and verified.").waitFor();
    assert.equal(await pane(page).getByRole("checkbox", { name: "Install when I quit" }).isChecked(), true);
    await pane(page).getByRole("button", { name: "Discard", exact: true }).click();
    await pane(page).getByRole("button", { name: "Restart to update", exact: true }).waitFor({ state: "detached" });
    await context.close();
  }
  // Automatic mode downloads on its own, arranged to install at the next quit.
  {
    const { page, context } = await open(browser, { welcomed: true, mode: "auto", scenario: { installable: true } });
    await page.waitForFunction(() => window.__calls.some(([c]) => c === "download_update"));
    await soon(() => calls(page, "download_update"), [{ installOnQuit: true }]);
    await context.close();
  }
  // Notify mode checks but never downloads.
  {
    const { page, context } = await open(browser, { welcomed: true, mode: "notify", scenario: { installable: true } });
    await page.waitForFunction(() => window.__calls.some(([c]) => c === "check_for_updates"));
    assert.equal((await calls(page, "download_update")).length, 0);
    await context.close();
  }

  // ── Not installable: falls back to GitHub ────────────────────────────────
  {
    const { page, context } = await open(browser, { welcomed: true });
    await page.getByRole("button", { name: "About Filewirl", exact: true }).click();
    const about = page.getByRole("dialog", { name: "Filewirl" });
    await about.getByRole("button", { name: "Check for updates", exact: true }).click();
    await about.getByText("Filewirl 0.2.0 is available").waitFor();
    await about.getByText(/can’t verify updates yet/).waitFor();
    assert.equal(await about.getByRole("button", { name: "Download update" }).count(), 0, "unverifiable updates are never downloaded in-app");
    await axe(page, "About with an update");
    await about.getByRole("button", { name: "Download from GitHub", exact: true }).click();
    await soon(() => calls(page, "open_filewirl_page"), [{ page: "release:v0.2.0" }]);
    await context.close();
  }

  // A long download shows how far it has got.
  {
    const { page, context } = await open(browser, { welcomed: true, scenario: { installable: true, slowDownload: true } });
    await settings(page);
    await pane(page).getByRole("button", { name: "Check for updates", exact: true }).click();
    await pane(page).getByRole("button", { name: "Download update", exact: true }).click();
    await pane(page).getByRole("progressbar", { name: "Download progress" }).waitFor();
    await pane(page).getByText("10.5 MB of 41.9 MB").waitFor();
    await axe(page, "Settings while downloading");
    await pane(page).getByText("Version 0.2.0 is downloaded and verified.").waitFor();
    assert.equal(await pane(page).getByRole("progressbar").count(), 0);
    await context.close();
  }
  // A download can be cancelled, and then started again.
  {
    const { page, context } = await open(browser, { welcomed: true, scenario: { installable: true, cancellable: true } });
    await settings(page);
    await pane(page).getByRole("button", { name: "Check for updates", exact: true }).click();
    await pane(page).getByRole("button", { name: "Download update", exact: true }).click();
    await pane(page).getByRole("button", { name: "Cancel download", exact: true }).click();
    await pane(page).getByText("Download cancelled. Nothing was changed.").waitFor();
    assert.equal(await pane(page).getByRole("button", { name: "Retry download" }).count(), 0, "cancelling is not a failure");
    await pane(page).getByRole("button", { name: "Download update", exact: true }).click();
    await pane(page).getByText("Version 0.2.0 is downloaded and verified.").waitFor();
    await context.close();
  }
  // A package-managed copy only says so; a failed install is reported.
  {
    const { page, context } = await open(browser, { welcomed: true, scenario: { managed: true } });
    await settings(page);
    await pane(page).getByRole("button", { name: "Check for updates", exact: true }).click();
    await pane(page).getByText(/package manager/).waitFor();
    assert.equal(await pane(page).getByRole("button", { name: "Download update" }).count(), 0);
    await pane(page).getByRole("button", { name: "View release on GitHub", exact: true }).waitFor();
    await context.close();
  }
  {
    const staged = { version: "0.2.0", install_on_quit: false, failed: true };
    const { page, context } = await open(browser, { welcomed: true, scenario: { staged } });
    await settings(page);
    await pane(page).getByText("Version 0.2.0 was not installed.").waitFor();
    await context.close();
  }

  // ── Failures are said plainly ────────────────────────────────────────────
  {
    const { page, context } = await open(browser, { welcomed: true, scenario: { checkError: "Couldn’t reach GitHub. Check your internet connection and try again." } });
    await settings(page);
    await pane(page).getByRole("button", { name: "Check for updates", exact: true }).click();
    await pane(page).getByText("Couldn’t reach GitHub.").waitFor();
    await context.close();
  }
  {
    const { page, context } = await open(browser, { welcomed: true, scenario: { installable: true, downloadError: "The update’s signature did not check out, so it was discarded. Nothing was installed." } });
    await settings(page);
    await pane(page).getByRole("button", { name: "Check for updates", exact: true }).click();
    await pane(page).getByRole("button", { name: "Download update", exact: true }).click();
    await pane(page).getByText(/signature did not check out/).waitFor();
    assert.equal(await pane(page).getByRole("button", { name: "Restart to update" }).count(), 0, "nothing is offered to install after a failed verification");
    await context.close();
  }
  {
    const { page, context } = await open(browser, { welcomed: true, scenario: { upToDate: true } });
    await settings(page);
    await pane(page).getByRole("button", { name: "Check for updates", exact: true }).click();
    await pane(page).getByText("You have the latest version.").waitFor();
    await context.close();
  }
  console.log("Welcome and update contracts passed.");
} finally {
  await browser?.close();
  server.close();
}
