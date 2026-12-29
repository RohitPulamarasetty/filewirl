// What the checks that work a tool's settings share: opening it ready to run, finding its
// controls, and changing one as a person would.
import { resolve } from "node:path";
import { within } from "./ui-wait.mjs";

const root = resolve(import.meta.dirname, "..");
// These checks ask whether a control works, not how fast. One that is missing or covered still fails.
export const PATIENCE = 10_000;

export const runs = ".tool-action-bar button.primary:visible, button.run:visible, .utility-actions button.choose:visible";
export const fields = 'main :is(input:not([type="file"]), select, textarea, [role="combobox"]):visible';
/** These open other settings, write the same size in another unit, or lead to another tool. */
export const doors = /^Custom|^(KB|MB|GB|Freeform|Range)$|^[\w ]+ tool$/;
/** Controls of the view, not of the job. */
export const views = /zoom|^page$|^page \d|go to page|seek|volume$|look at|find in|search|filter|choose a frame|reveal|divider|select (all|page)|^sort|rows per|column to|sheet shown/i;

/** Reset empties what these cannot run without: words, margins, tags or marks. */
export const needsWork = new Set(["watermark", "pdf-crop", "audio-tags", "pdf-sign", "pdf-redact", "pdf-header-footer", "redact", "pdf-image-watermark", "pdf-fill", "pdf-protect"]);

export const describe = (el) => {
  const text = (n) => (n?.textContent ?? "").trim().replace(/\s+/g, " ");
  const kind = el.getAttribute("role") === "combobox" ? "list" : el.tagName === "INPUT" ? el.type : el.tagName.toLowerCase();
  const own = el.getAttribute("aria-label") || [...(el.labels ?? [])].map(text).join(" ") || text(document.getElementById(el.getAttribute("aria-labelledby")?.split(" ")[0])) || el.placeholder || "";
  const group = el.closest("fieldset")?.querySelector("legend") ?? null;
  const set = el.closest('[role="radiogroup"], [role="group"]')?.getAttribute("aria-label") ?? text(group);
  return { kind, name: own.slice(0, 70), set: set.slice(0, 40), off: el.disabled || el.readOnly || el.getAttribute("aria-disabled") === "true", on: !!el.checked,
    value: el.value, min: el.min, max: el.max, step: el.step, view: !!el.closest(".preview-zoom, .combine-zoom, .transport, .pager, .page-viewer, .tw-top, .tool-action-bar") };
};

/** Where two requests part, for the message. */
export function difference(a, b) {
  let i = 0;
  while (a[i] === b[i] && i < a.length) i++;
  return `…${a.slice(Math.max(0, i - 40), i + 30)}… became …${b.slice(Math.max(0, i - 40), i + 30)}…`;
}

/** The settings are locked while a tool works. Nothing is looked at or changed until they open again. */
export const idle = (page) => page.waitForFunction(() => !document.querySelector(".tool-action-bar.is-busy"), null, { timeout: PATIENCE });

/** Presses a choice and makes sure it took. The input lies under its label, so only that is waived. */
export async function press(el) {
  const before = await el.isChecked();
  await el.waitForElementState("enabled", { timeout: PATIENCE });
  await el.waitForElementState("stable", { timeout: PATIENCE });
  await el.click({ force: true, timeout: PATIENCE });
  // A choice that is no longer there was replaced by what it brought.
  if (!(await within(2000, () => el.isChecked().then((now) => now !== before, () => true)))) throw new Error("the click changed nothing");
}

/** `el` is the element itself, not its place in a list that a setting may lengthen. */
export async function change(page, el, d) {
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

/** Opens a tool as a person would, by search, and gives it what it needs to be ready to run. */
export async function openTool(page, base, tool, words = true) {
  await page.goto(tool.open ? `${base}/?open-formats` : base);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  await page.evaluate((id) => (window.__tool = id), tool.id);
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(tool.title);
  await page.keyboard.press("Enter");
  await page.getByRole("heading", { level: 1, name: tool.title }).waitFor();
  const set = filler(page);
  if (tool.id === "qr-create") await set("Text or link", "https://example.com");
  if (tool.id === "barcode-create") await set("Text or number", "4006381333931");
  await page.locator("main :is(button.choose, button.text-link):visible").filter({ hasText: /^(Choose (files|images|image|PDFs|PDF|GIF)|Use a list of lines( instead)?)$/ }).first().click();
  await page.waitForTimeout(450);
  if (words) await giveWork(page, tool);
}

const filler = (page) => async (label, value) => {
  const box = page.locator("main").getByLabel(label).and(page.locator("input:visible, textarea:visible")).first();
  await box.waitFor({ timeout: PATIENCE }); // it may come with the file, whenever that is read
  if (!(await box.inputValue())) await box.fill(value);
};

/** The words, marks or pages a tool can't start without. */
export async function giveWork(page, tool) {
  const main = page.locator("main"), set = filler(page);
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
}
