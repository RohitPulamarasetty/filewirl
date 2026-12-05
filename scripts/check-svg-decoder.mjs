// Independent Chromium SVG reference rendering. Uses private temporary fixtures.
import assert from "node:assert/strict";
import { mkdtemp, writeFile, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { chromium } from "../website/node_modules/playwright/index.mjs";
const [binary] = process.argv.slice(2);
assert(binary, "Usage: node scripts/check-svg-decoder.mjs ENGINE");
const engine = resolve(binary);
const temporary = await mkdtemp(join(tmpdir(), "filewirl-svg-reference-"));
const server = createServer((_, response) => response.end("<!doctype html><title>SVG decoder check</title>"));
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
let browser;
try {
  browser = await chromium.launch({ headless: true, ...(process.env.FILEWIRL_CHROMIUM ? { executablePath: process.env.FILEWIRL_CHROMIUM } : {}) });
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  const fixtures = [
    '<rect width="20" height="20" fill="#2468ac"/><rect x="20" width="10" height="20" fill="red" fill-opacity="0.5"/>',
    '<defs><linearGradient id="g"><stop stop-color="black"/><stop offset="1" stop-color="white"/></linearGradient></defs><rect width="40" height="20" fill="url(#g)"/>',
    '<defs><rect id="r" width="40" height="20" fill="#2468ac"/><clipPath id="c"><rect width="20" height="10"/></clipPath></defs><use href="#r" clip-path="url(#c)"/>',
    '<g transform="translate(5,5)"><rect width="15" height="10" fill="#2468ac" opacity="0.5"/></g>',
    '<defs><mask id="m"><rect width="20" height="20" fill="white"/></mask></defs><rect width="40" height="20" fill="red" mask="url(#m)"/>',
  ];
  for (const [index, body] of fixtures.entries()) {
    const text = `<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">${body}</svg>`;
    const input = join(temporary, `vector-${index}.svg`);
    await writeFile(input, text, { flag: "wx" });
    const result = JSON.parse(execFileSync(engine, ["convert", input, "--to", "png", "--json"], { encoding: "utf8" }));
    const done = result.results[0].result;
    const png = await readFile(done.output);
    assert.equal(done.output_bytes, png.length);
    const comparison = await page.evaluate(async ({ text, png }) => {
      const raster = async (url) => {
        const img = new Image(); img.src = url; await img.decode();
        const canvas = document.createElement("canvas"); canvas.width = 40; canvas.height = 20;
        const context = canvas.getContext("2d"); context.drawImage(img, 0, 0);
        return context.getImageData(0, 0, 40, 20).data;
      };
      const actual = await raster(`data:image/png;base64,${png}`);
      const expected = await raster(`data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`);
      let difference = 0;
      for (let i = 0; i < actual.length; i += 4) {
        difference = Math.max(difference, Math.abs(actual[i+3] - expected[i+3]));
        if (actual[i+3] && expected[i+3]) for (let c = 0; c < 3; c++) difference = Math.max(difference, Math.abs(actual[i+c] - expected[i+c]));
      }
      return difference;
    }, { text, png: png.toString("base64") });
    assert(comparison <= 1, `SVG reference ${index} differs by ${comparison}`);
    assert.equal(await readFile(input, "utf8"), text);
  }
  console.log(`Independent Chromium SVG rendering: ${fixtures.length} full-raster rectangle/alpha/gradient/use/clip/mask/transform references passed (maximum channel tolerance 1).`);
} finally {
  await browser?.close();
  server.close();
  await rm(temporary, { recursive: true, force: true });
}
