// The chosen files on every section page: the bar says how many there are, opens the
// list, takes one off, clears, and adds; a drop on the page is added, too. Verify a
// file and Extract GIF frames keep lists of their own and take drops as well.
//
//   node scripts/check-selection.mjs
//   FILEWIRL_TEST_BROWSER=webkit node scripts/check-selection.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";
import { soon } from "./ui-wait.mjs";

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

/** The native side for this check: lists that really grow, shrink and empty. */
function lists() {
  const real = window.__TAURI_INTERNALS__.invoke, held = { image: [], pdf: [], file: [], checksum: [] };
  let n = 0;
  const image = (name) => ({ id: `i${++n}`, name, info: { format: "png", width: 40, height: 30, bytes: 900, orientation: 1 } });
  const whole = (id, name, pages) => ({ id, name, info: { pages, version: "1.7", bytes: 120_000 * pages, title: "Annual report 2026", author: "Alex Morgan", subject: null, keywords: null, creator: null, producer: "Example writer", xmp: false, outlines: true, forms: true, tagged: false, protected: false, links: true, chapters: pages > 4 ? [["Overview", 2], ["Accounts", 6]] : [], sizes: Array.from({ length: pages }, () => [595, 842, 0]) } });
  const pdf = (name) => whole(`p${++n}`, name, 2);
  const file = (name, family) => ({ id: `f${++n}`, name, report: { format: name.split(".").pop(), family, bytes: 5000, items: [] } });
  const kinds = { Documents: ["docx", "document"], Presentations: ["pptx", "presentation"], Spreadsheets: ["xlsx", "spreadsheet"], "Data and text": ["json", "data"], Archives: ["zip", "archive"], Audio: ["mp3", "audio"], Video: ["mp4", "video"], "File utilities": ["docx", "document"] };
  const more = (make) => [make(`first-${++n}`), make(`second-${++n}`)];
  const files = () => more((stem) => file(`${stem}.${kinds[window.__section][0]}`, kinds[window.__section][1]));
  window.__takes = {};
  window.__send = (kind, message) => window.__native.drops[kind].onmessage(message);
  window.__add = { file: () => (held.file.push(...files()), [...held.file]), pdf: () => (held.pdf.push(...more((s) => pdf(`${s}.pdf`))), [...held.pdf]), checksum: () => (held.checksum.push(...more((s) => ({ id: s, name: `${s}.iso`, bytes: 7000 }))), [...held.checksum]) };
  const drop = (list, id) => held[list].splice(held[list].findIndex((f) => f.id === id), 1);
  window.__TAURI_INTERNALS__.invoke = async (command, args) => {
    if (command === "choose_images") { const next = more((s) => image(`${s}.png`)); held.image = args.append ? [...held.image, ...next] : next; return { files: held.image, skipped: args.append ? [] : ["damaged.png"] }; }
    if (command === "enable_image_drop") window.__takes.image = args;
    if (command === "clear_selection") held.image = [];
    if (command === "keep_images") held.image = held.image.filter((f) => args.ids.includes(f.id));
    if (command === "choose_pdfs") return { documents: window.__add.pdf(), rejected: [] };
    if (command === "remove_pdf") return drop("pdf", args.id), [...held.pdf];
    if (command === "clear_pdfs") return (held.pdf = []), null;
    if (command === "enable_pdf_drop") window.__takes.pdf = args;
    if (command === "choose_documents") return { files: window.__add.file(), rejected: [] };
    if (command === "remove_document") return drop("file", args.id), [...held.file];
    if (command === "clear_documents") return (held.file = []), null;
    if (command === "enable_file_drop") window.__takes.file = args;
    if (command === "choose_files") return args.append ? window.__add.checksum() : ((held.checksum = []), window.__add.checksum());
    if (command === "clear_files") return (held.checksum = args?.ids ? held.checksum.filter((f) => !args.ids.includes(f.id)) : []), null;
    return real(command, args);
  };
}

const sections = ["Images", "PDF", "Documents", "Presentations", "Spreadsheets", "Data and text", "Archives", "Audio", "Video", "File utilities"];
const sizes = [[1280, 860], [900, 640], [390, 700]];
const only = process.env.FILEWIRL_ONLY?.split(",");
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch();
const problems = [];

async function open(width, height, section) {
  const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce", locale: "en-US" });
  await context.addInitScript(toolDoubles);
  await context.addInitScript(lists);
  await context.addInitScript((name) => (window.__section = name), section);
  const page = await context.newPage();
  page.setDefaultTimeout(15_000);
  page.on("pageerror", (e) => problems.push(`${section} ${width}: ${e.message}`));
  await page.goto(base);
  await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
  return { context, page };
}
async function search(page, words) {
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(words);
  await page.keyboard.press("Enter");
}

async function sectionPage(section, [width, height]) {
  const { context, page } = await open(width, height, section), where = `${section} at ${width}`;
  const nav = page.locator("nav, aside").getByRole("button", { name: section, exact: true }).first();
  if (!(await nav.isVisible())) await page.getByRole("button", { name: /navigation|sidebar|menu/i }).filter({ visible: true }).first().click();
  await nav.click();
  await page.getByRole("heading", { level: 1, name: section === "PDF" ? "PDF tools" : section }).waitFor();
  const bar = page.locator(".selection-bar:visible"), count = bar.locator(".selection-summary");
  const many = section === "Images" ? "images" : section === "PDF" ? "PDFs" : "files";
  const add = bar.getByRole("button", { name: `+ Add ${many}`, exact: true });
  assert.equal(await count.count(), 0, `${where}: something is chosen before anything was added`);
  await add.click();
  await soon(() => count.innerText().then((t) => t.includes(`2 ${many} selected`)), true, `${where}: 2 added`);
  await add.click();
  await soon(() => count.innerText().then((t) => t.includes(`4 ${many} selected`)), true, `${where}: 2 more added`);
  await count.click();
  const list = page.getByRole("list", { name: section === "Images" ? "Selected images" : section === "PDF" ? "Selected PDFs" : "Selected files" });
  const rows = list.getByRole("listitem");
  assert.equal(await rows.count(), 4, `${where}: the list`);
  await list.getByRole("button", { name: /^Remove / }).first().click();
  await soon(() => rows.count(), 3, `${where}: one removed`);
  // A drop on the page adds to what is there.
  if (section !== "Images") {
    await page.evaluate((pdf) => pdf
      ? window.__send("pdf", { state: "accepted", choice: { documents: window.__add.pdf(), rejected: [] } })
      : window.__send("file", { state: "accepted", choice: { files: window.__add.file(), rejected: [{ name: "locked.bin", message: "It could not be read." }] } }), section === "PDF");
    await soon(() => rows.count(), 5, `${where}: two dropped`);
    if (section !== "PDF") await page.getByText("locked.bin: It could not be read.").filter({ visible: true }).waitFor();
  }
  const takes = await page.evaluate(() => window.__takes);
  if (section === "Images") assert.equal(takes.image.append, true, `${where}: a drop would replace the images`);
  else if (section === "PDF") assert.equal(takes.pdf.landing, true, `${where}: other files would be refused`);
  else if (["Archives", "File utilities"].includes(section)) assert.equal(takes.file.takes, null, `${where}: takes any file`);
  else assert.ok(takes.file.takes.length && !takes.file.takes.includes("*") && !takes.file.takes.includes("png"), `${where}: other files would stay here`);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false, `${where}: scrolls sideways`);
  for (const box of [await bar.boundingBox(), await list.boundingBox()]) assert.ok(box.x >= 0 && box.x + box.width <= width, `${where}: outside the window`);
  await bar.getByRole("button", { name: "Clear", exact: true }).click();
  await soon(() => count.count(), 0, `${where}: cleared`);
  assert.equal(await list.count(), 0, `${where}: the list stayed after Clear`);
  await add.click();
  await soon(() => count.innerText().then((t) => t.includes(`2 ${many} selected`)), true, `${where}: added after Clear`);
  await context.close();
}

async function verifyPage() {
  const { context, page } = await open(1280, 860, "Verify a file");
  await search(page, "Verify a file");
  await page.getByRole("heading", { level: 1, name: "Verify a file" }).waitFor();
  await soon(() => page.evaluate(() => !!window.__native.drops.checksum), true, "Verify a file: takes drops");
  const rows = page.locator(".ck-file");
  await page.evaluate(() => window.__send("checksum", { state: "files", files: window.__add.checksum() }));
  await soon(() => rows.count(), 2, "Verify a file: two dropped");
  await page.getByRole("button", { name: "Add files", exact: true }).click();
  await soon(() => rows.count(), 4, "Verify a file: two added");
  await page.getByRole("button", { name: /^Manage files/ }).click();
  await page.locator(".fm-list").getByRole("button", { name: /^Remove / }).first().click();
  await soon(() => rows.count(), 3, "Verify a file: one removed");
  await page.evaluate(() => window.__send("checksum", { state: "failed", message: "Choose a regular file, not a folder or device." }));
  await page.getByText("Choose a regular file, not a folder or device.").first().waitFor();
  await page.getByRole("button", { name: "Clear all files" }).click();
  await soon(() => rows.count(), 0, "Verify a file: cleared");
  await search(page, "Extract GIF frames");
  await page.getByRole("heading", { level: 1, name: "Extract GIF frames" }).waitFor();
  await soon(() => page.evaluate(() => !!window.__native.drops.animation && !window.__native.drops.checksum), true, "Extract GIF frames: takes drops");
  await page.evaluate(async () => window.__send("animation", { state: "animation", animation: await window.__TAURI_INTERNALS__.invoke("choose_animation", {}) }));
  await page.getByText("loading-spinner-animation.gif").first().waitFor();
  await context.close();
}

const jobs = [verifyPage, ...sizes.flatMap((size) => sections.filter((s) => !only || only.includes(s)).map((section) => () => sectionPage(section, size).catch((e) => { throw Error(e.message.includes(section) ? e.message : `${section}: ${e.message}`); })))];
await Promise.all(Array.from({ length: 4 }, async () => {
  for (let job; (job = jobs.shift());) await job().catch((e) => problems.push(e.message.split("\n").slice(0, 3).join(" ")));
}));
await browser.close();
server.close();
assert.deepEqual(problems, []);
console.log(`Selection checks passed: ${sections.length} section pages at ${sizes.length} sizes, Verify a file and Extract GIF frames.`);
