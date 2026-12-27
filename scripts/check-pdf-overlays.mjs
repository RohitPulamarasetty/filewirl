// What Studio draws over a PDF page is where the engine puts it in the saved file:
// watermarks, page numbers, headers and footers, added shapes and text, redactions and
// picture watermarks, on upright, wide and turned pages.
// Each request the page would send is run by the real engine on blank pages, the
// result is drawn again, and the ink of both is compared.
//   FILEWIRL_ENGINE=target/debug/filewirl node scripts/check-pdf-overlays.mjs
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, resolve, sep } from "node:path";
import { chromium, webkit } from "../website/node_modules/playwright/index.mjs";
import { toolDoubles } from "./tool-doubles.mjs";

const root = resolve(import.meta.dirname, "..");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const engine = resolve(process.env.FILEWIRL_ENGINE ?? resolve(root, "target/debug/filewirl"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
  const body = path.startsWith(web + sep) && types[extname(path)] ? await readFile(path).catch(() => null) : null;
  res.writeHead(body ? 200 : 404, { "content-type": types[extname(path)] ?? "text/plain" });
  res.end(body ?? "");
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const work = await mkdtemp(join(tmpdir(), "filewirl-overlays-"));
const browser = await (process.env.FILEWIRL_TEST_BROWSER === "webkit" ? webkit : chromium).launch();

/** Blank pages of one size. */
function blank(pages, [w, h, turn]) {
  const objects = ["<< /Type /Catalog /Pages 2 0 R >>", `<< /Type /Pages /Count ${pages} /Kids [${Array.from({ length: pages }, (_, i) => `${i + 3} 0 R`).join(" ")}] >>`,
    ...Array.from({ length: pages }, () => `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${w} ${h}] /Rotate ${turn} /Resources << >> >>`)];
  let text = "%PDF-1.7\n";
  const at = objects.map((o, i) => { const start = text.length; text += `${i + 1} 0 obj\n${o}\nendobj\n`; return start; });
  const table = text.length;
  text += `xref\n0 ${at.length + 1}\n0000000000 65535 f \n${at.map((n) => `${String(n).padStart(10, "0")} 00000 n \n`).join("")}trailer\n<< /Size ${at.length + 1} /Root 1 0 R >>\nstartxref\n${table}\n%%EOF\n`;
  return text;
}
/** One request to the engine; returns its last event. The other pages go on working meanwhile. */
async function run(request) {
  const child = spawn(engine, ["worker"], { stdio: ["pipe", "pipe", "ignore"] });
  child.stdin.end(JSON.stringify({ protocol: 1, ...request }));
  let out = "";
  for await (const part of child.stdout.setEncoding("utf8")) out += part;
  return JSON.parse(out.trim().split("\n").at(-1));
}
/** The box around everything that is not paper, in points. */
const ink = (page, source, width, height) => page.evaluate(async ([source, width, height]) => {
  const picture = new Image();
  picture.src = source;
  await picture.decode();
  const canvas = Object.assign(document.createElement("canvas"), { width: width * 2, height: height * 2 }), g = canvas.getContext("2d");
  g.fillStyle = "#fff";
  g.fillRect(0, 0, canvas.width, canvas.height);
  g.drawImage(picture, 0, 0, canvas.width, canvas.height);
  const { data } = g.getImageData(0, 0, canvas.width, canvas.height), box = [Infinity, Infinity, -1, -1];
  // The outermost points of a screenshot belong to the surroundings.
  for (let y = 4; y < canvas.height - 4; y++) for (let x = 4; x < canvas.width - 4; x++) {
    const i = (y * canvas.width + x) * 4;
    if (Math.min(data[i], data[i + 1], data[i + 2]) < 236) box[0] = Math.min(box[0], x), box[1] = Math.min(box[1], y), box[2] = Math.max(box[2], x + 1), box[3] = Math.max(box[3], y + 1);
  }
  return box.map((v) => v / 2);
}, [source, width, height]);

const shapes = [[595, 842, 0], [842, 595, 0], [595, 842, 90], [612, 792, 270], [200, 300, 0]];
const cases = [
  ["pdf-watermark", "Watermark PDF", "diagonal", async () => {}],
  ["pdf-watermark", "Watermark PDF", "top right", async (page) => page.getByRole("button", { name: "Top right", exact: true }).or(page.getByRole("radio", { name: "Top right", exact: true })).first().click()],
  ["pdf-number", "Add page numbers", "numbers", async () => {}],
  ["pdf-header-footer", "Headers and footers", "corners", async (page) => {
    const boxes = page.locator('main input[type="text"]:visible');
    for (const [i, text] of ["Quarterly report", "Draft", "Page {n}"].entries()) if (i < (await boxes.count())) await boxes.nth(i).fill(text);
  }],
];
/** The page editor: what is added, and how. */
const add = (name) => async (page) => {
  await page.getByRole("button", { name, exact: true }).first().click();
  const middle = page.getByRole("button", { name: "Add in the middle of the page" });
  if (await middle.isVisible().catch(() => false)) await middle.click();
};
const edits = [
  ["pdf-sign", "Sign PDF", "rectangle", add("Rectangle")],
  ["pdf-sign", "Sign PDF", "ellipse", add("Ellipse")],
  ["pdf-sign", "Sign PDF", "arrow", add("Arrow")],
  ["pdf-sign", "Sign PDF", "date", add("Date")],
  ["pdf-redact", "Redact PDF", "area", add("Add an area to this page")],
  ["pdf-image-watermark", "Image watermark on PDF", "picture", (page) => page.locator('main input[type="file"]').first().setInputFiles(resolve(root, "website/assets/icon-192.png"))],
];
let compared = 0;
const wrong = [];
try {
  const jobs = shapes.flatMap((shape, s) => [...cases, ...edits].map((c, i) => [shape, c, `${s}-${i}`]));
  await Promise.all(Array.from({ length: 4 }, async () => {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 900 }, reducedMotion: "reduce" })).newPage();
    page.setDefaultTimeout(6000);
    await page.addInitScript(toolDoubles);
    await page.addInitScript(() => {
      const native = window.__TAURI_INTERNALS__, real = native.invoke;
      native.invoke = async (command, args, ...rest) => {
        if (args?.progress) { window.__job = args; throw "Stopped by the test."; }
        if (command === "pdf_pages") return args.pages.map((page) => ({ page, picture: window.__paper }));
        const answer = await real(command, args, ...rest), shape = JSON.parse(sessionStorage.getItem("shape") ?? "null");
        if (command === "choose_pdfs" && shape) for (const d of answer.documents) d.info.sizes = d.info.sizes.map(() => shape);
        if (command === "pdf_edit_info" && shape) answer.pages = answer.pages.map((p) => ({ ...p, width: shape[2] % 180 ? shape[1] : shape[0], height: shape[2] % 180 ? shape[0] : shape[1] }));
        return answer;
      };
    });
    for (let job; (job = jobs.shift()); ) {
      const [shape, [id, title, name, prepare], n] = job, label = `${id} ${name} on ${shape.join("×")}`;
      const [w, h] = shape[2] % 180 ? [shape[1], shape[0]] : shape;
      await page.goto(`http://127.0.0.1:${server.address().port}`);
      await page.evaluate(([t, s, w, h]) => {
        window.__tool = t; window.__job = null; sessionStorage.setItem("shape", JSON.stringify(s));
        const paper = Object.assign(document.createElement("canvas"), { width: w, height: h }), g = paper.getContext("2d");
        g.fillStyle = "#fff"; g.fillRect(0, 0, w, h);
        window.__paper = paper.toDataURL("image/png");
      }, [id, shape, w, h]);
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find the right tool" }).last().fill(title);
      await page.keyboard.press("Enter");
      await page.locator("main button.choose:visible").first().click();
      await page.locator(".pdf-settings:visible").first().waitFor();
      await prepare(page);
      await page.waitForTimeout(350);
      const input = join(work, `${n}.pdf`), edit = edits.some((e) => e[2] === name);
      await writeFile(input, blank(12, shape));
      let shown, request;
      if (edit) {
        // Only the additions, without the handles around the chosen one.
        const paper = page.locator(".stage-paper:visible");
        await page.addStyleTag({ content: ".stage-handle, .stage-hit { visibility: hidden !important } .stage-box, .stage-paper { outline: 0 !important; box-shadow: none !important; border-color: transparent !important } .stage-paper { border-radius: 0 !important }" });
        await page.waitForTimeout(250);
        shown = "data:image/png;base64," + (await paper.screenshot({ animations: "disabled" })).toString("base64");
        if (process.env.FILEWIRL_SHOTS) await paper.screenshot({ path: join(process.env.FILEWIRL_SHOTS, `${n}-shown.png`) });
      } else {
        const drawn = await page.locator("svg.pdf-marks").first().evaluate((svg, [w, h]) => {
          const copy = svg.cloneNode(true);
          for (const [k, v] of Object.entries({ xmlns: "http://www.w3.org/2000/svg", width: w * 2, height: h * 2 })) copy.setAttribute(k, v);
          copy.removeAttribute("class");
          return { box: svg.getAttribute("viewBox"), source: "data:image/svg+xml," + encodeURIComponent(copy.outerHTML) };
        }, [w, h]);
        assert.equal(drawn.box, `0 0 ${w} ${h}`, `${label}: the page is drawn the way it is shown`);
        shown = drawn.source;
      }
      await page.locator(".tool-action-bar button.primary:visible").click();
      const sure = page.locator("dialog[open]").getByRole("button").last();
      if (id === "pdf-redact") await sure.click();
      await page.waitForFunction(() => window.__job);
      ({ request } = await page.evaluate(() => window.__job));
      if (edit && request.pictures.length) {
        const picture = join(work, `${n}-mark.png`);
        await writeFile(picture, Buffer.from(request.pictures[0], "base64"));
        request.action.source = { path: picture };
      }
      const saved = await run(edit ? { operation: "pdf_edit", input, action: request.action, output_dir: work, name: `${n}-saved` }
        : { operation: "pdf_organize", inputs: [input], pages: request.pages.map((r) => [0, r.first, r.last, r.rotate]), options: { ...request.options, name: `${n}-saved` }, output_dir: work });
      const file = JSON.stringify(saved).match(/"((?:[^"\\]|\\.)*\.pdf)"/g)?.map((p) => JSON.parse(p)).find((p) => p !== input);
      assert.ok(file, `${label}: ${JSON.stringify(saved).slice(0, 300)}`);
      const pictures = await run({ operation: "pdf_to_images", inputs: [resolve(work, file)], export: { format: "png", dpi: 144, pages: [[1, 1]] }, output_dir: work });
      const png = JSON.stringify(pictures).match(/"((?:[^"\\]|\\.)*\.png)"/g)?.map((p) => JSON.parse(p))[0];
      assert.ok(png, `${label}: ${JSON.stringify(pictures).slice(0, 300)}`);
      const bytes = await readFile(resolve(work, png));
      if (process.env.FILEWIRL_SHOTS) await writeFile(join(process.env.FILEWIRL_SHOTS, `${n}-saved.png`), bytes);
      const seen = await ink(page, shown, w, h), real = await ink(page, "data:image/png;base64," + bytes.toString("base64"), w, h);
      const off = Math.max(...seen.map((v, i) => Math.abs(v - real[i])));
      if (process.env.FILEWIRL_LIST) console.log(label, "off by", off, "shown", seen, "saved", real);
      if (!(off <= 3)) wrong.push(`${label}: shown at ${seen}, saved at ${real}`);
      compared++;
    }
  }));
  assert.deepEqual(wrong, []);
  console.log(`✓ PDF marks: ${compared} previews lie where the saved file has them, within 3 points`);
} finally {
  await browser.close();
  server.close();
  await rm(work, { recursive: true, force: true });
}
