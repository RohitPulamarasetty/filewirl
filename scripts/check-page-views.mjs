// Slides and document pages driven like a person would: thumbnails, arrow keys,
// speaker notes, going to a page that has not been drawn yet, and zoom.
//   FILEWIRL_SHOTS=/tmp/pages node scripts/check-page-views.mjs
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import { extname, join, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { AxeBuilder } from "../website/node_modules/@axe-core/playwright/dist/index.mjs";
import JSZip from "../apps/studio/node_modules/jszip/lib/index.js";
import { toolDoubles } from "./tool-doubles.mjs";

const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(import.meta.dirname, "../apps/studio/dist"));
const shots = process.env.FILEWIRL_SHOTS;
if (shots) await mkdir(shots, { recursive: true });
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  const body = path.startsWith(web + sep) && types[extname(path)] ? await readFile(path).catch(() => null) : null;
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch();

/** Five slides, the second with notes and the fourth hidden. */
async function deck() {
  const zip = new JSZip(), a = "http://schemas.openxmlformats.org/drawingml/2006/main", p = "http://schemas.openxmlformats.org/presentationml/2006/main", r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
  const rel = (id, type, target) => `<Relationship Id="${id}" Type="${r}/${type}" Target="${target}"/>`;
  const rels = (inside) => `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${inside}</Relationships>`;
  const shape = (type, y, h, text) => `<p:sp><p:nvSpPr><p:cNvPr id="2" name="t"/><p:cNvSpPr/><p:nvPr><p:ph type="${type}"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="600000" y="${y}"/><a:ext cx="10900000" cy="${h}"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/>${text.map((t) => `<a:p><a:r><a:t>${t}</a:t></a:r></a:p>`).join("")}</p:txBody></p:sp>`;
  const doc = (tag, inside, more = "") => `<?xml version="1.0"?><p:${tag} xmlns:a="${a}" xmlns:p="${p}" xmlns:r="${r}"${more}>${inside}</p:${tag}>`;
  const tree = (inside) => `<p:cSld><p:spTree>${inside}</p:spTree></p:cSld>`;
  const titles = ["Coastal survey", "What we found", "Costs", "Spare figures", "Next steps"];
  zip.file("[Content_Types].xml", `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/></Types>`);
  zip.file("_rels/.rels", rels(rel("rId1", "officeDocument", "ppt/presentation.xml")));
  zip.file("ppt/presentation.xml", doc("presentation", `<p:sldIdLst>${titles.map((_, i) => `<p:sldId id="${256 + i}" r:id="rId${i + 1}"/>`).join("")}</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/>`));
  zip.file("ppt/_rels/presentation.xml.rels", rels(titles.map((_, i) => rel(`rId${i + 1}`, "slide", `slides/slide${i + 1}.xml`)).join("")));
  titles.forEach((title, i) => zip.file(`ppt/slides/slide${i + 1}.xml`, doc("sld", tree(shape("title", 500000, 1200000, [title]) + shape("body", 2000000, 3800000, ["First point", "Second point"])), i === 3 ? ' show="0"' : "")));
  zip.file("ppt/slides/_rels/slide2.xml.rels", rels(rel("rId1", "notesSlide", "../notesSlides/notesSlide1.xml")));
  zip.file("ppt/notesSlides/notesSlide1.xml", doc("notes", tree(shape("body", 0, 100, ["Mention the storm.", "Then the map."]))));
  return [...(await zip.generateAsync({ type: "uint8array" }))];
}
const slidesFile = await deck();

try {
  await Promise.all(["light", "dark"].map(async (theme) => {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 860 }, colorScheme: theme, reducedMotion: "reduce" })).newPage();
    page.setDefaultTimeout(8000);
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(toolDoubles);
    await page.addInitScript((file) => {
      const real = window.__TAURI_INTERNALS__.invoke;
      window.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === "preview_bytes") return new Uint8Array(file).buffer;
        if (command === "document_layout") return Array.from({ length: 30 }, () => [595, 842]);
        if (command === "document_pages") {
          const draw = (page) => ({ page, width: 595, height: 842, picture: `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="595" height="842"><rect width="595" height="842" fill="white"/><text x="60" y="120" font-size="40">Page ${page}</text></svg>`)}` });
          for (const page of args.pages) (window.__asked ??= []).push(`${page}@${args.maxEdge}`);
          return args.pages.map(draw);
        }
        return real(command, args);
      };
    }, slidesFile);
    const open = async (id, title, ready = ".tw-settings:visible") => {
      await page.goto(`http://127.0.0.1:${server.address().port}`);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await page.evaluate((t) => (window.__tool = t), id);
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(title);
      await page.keyboard.press("Enter");
      await page.locator("main button.choose:visible").filter({ hasText: /^Choose/ }).first().click();
      await page.locator(ready).first().waitFor();
    };
    const shot = async (name) => {
      if (shots) await page.screenshot({ path: join(shots, `${name}-${theme}.png`) });
      const found = (await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze()).violations;
      assert.deepEqual(found.map((v) => `${name} ${v.id} ${v.nodes.map((n) => n.target).join(" ")}`), []);
    };
    const pager = (name) => page.getByRole("group", { name: new RegExp(`^${name} of `) });
    await open("slides-convert", "Convert presentations", ".document-preview");
    const shown = page.locator(".show .slide");
    await shown.getByText("Coastal survey").waitFor();
    assert.equal(await page.locator(".thumbs li").count(), 5);
    assert.match(await page.locator(".thumbs li").nth(3).textContent(), /hidden/);
    await pager("Slides").getByRole("button", { name: "Next slide" }).click();
    await shown.getByText("What we found").waitFor();
    await page.getByText("Mention the storm.").waitFor();
    await shot("slides");
    await page.getByRole("button", { name: "Show slide 5" }).click();
    await shown.getByText("Next steps").waitFor();
    assert(await pager("Slides").getByRole("button", { name: "Next slide" }).isDisabled());
    await page.keyboard.press("ArrowLeft");
    await shown.getByText("Spare figures").waitFor();
    await page.keyboard.press("Home");
    await shown.getByText("Coastal survey").waitFor();

    await open("pdf-text", "Extract PDF text", ".document-preview");
    const box = pager("Pages").getByRole("spinbutton", { name: "Page" });
    await page.locator('[data-page="1"]').waitFor();
    assert(await page.locator("[data-page]").count() < 13, "pages are drawn as they are needed");
    await box.fill("17");
    await page.keyboard.press("Enter");
    await page.locator('[data-page="17"]').waitFor();
    await page.waitForFunction(() => { const p = document.querySelector('[data-page="17"]')?.getBoundingClientRect(), r = document.querySelector(".document-preview").getBoundingClientRect(); return p && Math.abs(p.top - r.top - parseFloat(getComputedStyle(document.querySelector(".document-preview")).paddingTop)) < 4; });
    assert.equal(await box.inputValue(), "17");
    await page.locator('[data-page="17"] img').first().waitFor();
    assert(!(await page.evaluate(() => window.__asked.some((a) => /^(5|8|11)@/.test(a)))), "pages jumped over are never drawn");
    await page.locator(".document-preview").evaluate((e) => { e.scrollTop = 0; });
    await page.waitForFunction(() => document.querySelector(".pager input").value === "1");
    const wide = (await page.locator(`[data-page="1"] .sheet`).boundingBox()).width;
    await pager("Pages").getByRole("button", { name: "Zoom in" }).click();
    await pager("Pages").getByRole("button", { name: "Zoom in" }).click();
    const wider = (await page.locator(`[data-page="1"] .sheet`).boundingBox()).width;
    assert(wider > wide * 1.3, `${wide} to ${wider}`);
    await shot("pages");
    // In a narrow result panel the page and zoom controls stay on one line, and no field shows the browser's arrows.
    const bar = await page.evaluate(() => {
      const row = document.querySelector(".pager-row");
      const lines = (width) => { row.style.width = width; return new Set([...row.querySelectorAll("button")].filter((b) => b.offsetParent).map((b) => Math.round(b.getBoundingClientRect().top))).size; };
      const size = (e) => getComputedStyle(e).fontSize;
      const even = size(row.querySelector("label span")) === size(row.querySelector(".pager > span"));
      const found = { even, narrow: lines("250px"), past: row.querySelector(".pager").scrollWidth > row.clientWidth, field: getComputedStyle(row.querySelector("input")).appearance };
      row.style.width = "";
      return found;
    });
    assert.deepEqual(bar, { even: true, narrow: 1, past: false, field: "textfield" });
    assert.equal(await box.count(), 1, "the page field keeps its name");
    assert.deepEqual(await page.evaluate(() => window.__asked.filter((n, i, all) => all.indexOf(n) !== i)), [], "no page is read twice");

    assert.deepEqual(errors, []);
    await page.context().close();
  }));
  console.log("✓ Slides and pages: thumbnails, keys, notes, going to a page and zoom; both themes, axe clean");
} finally {
  await browser.close();
  server.close();
}
