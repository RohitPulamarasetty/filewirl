// Search relevance contracts: realistic requests must find the right tool,
// with understood settings, offline and without exact tool names.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { searchTools, searchPlatform, distance } from "../apps/studio/src/search.ts";
const root = resolve(import.meta.dirname, "..");
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const top = (q, n = 1) => searchTools(q, registry).results.slice(0, n).map((r) => r.tool.id);
const first = (q) => searchTools(q, registry).results[0];
const cases = [
  ["HEIC to JPG", null, /HEIC/],
  ["png to jpg", "convert", null, { format: "jpeg" }],
  ["avif to jpg", "convert", null, { format: "jpeg" }],
  ["jxl to png", "convert", null, { format: "png" }],
  ["jpeg2000 to jpg", "convert", null, { format: "jpeg" }],
  ["j2k to png", "convert", null, { format: "png" }],
  ["png to avif", "convert", null, { format: "avif" }],
  ["png to jpeg xl", "convert", null, { format: "jxl" }],
  ["photos to jxl", "convert", null, { format: "jxl" }],
  ["jpeg 2000 to png", "convert", null, { format: "png" }],
  ["convert webp into png", "convert", null, { format: "png" }],
  ["jpg to pdf", "images-pdf"],
  ["combine photos into pdf", "images-pdf"],
  ["make photo smaller", ["compress", "resize"]],
  ["compress below 100 KB", "compress", null, { targetKB: 100 }],
  ["under 2mb", "compress", null, { targetKB: 2000 }],
  ["remove GPS information", "metadata"],
  ["remove location from photo", "metadata"],
  ["make background transparent", null, /Background removal/],
  ["extract sound from mp4", null, /Video tools/],
  ["remove pages 3 to 5", "pdf-organize"],
  ["stitch photos side by side", "combine"],
  ["collage", "combine"],
  ["contact sheet", "combine"],
  ["blur faces", "redact"],
  ["pixelate number plate", "redact"],
  ["compres", "compress"],
  ["rezise", "resize"],
  ["watermrk", "watermark"],
  ["wat", "watermark"],
  ["favicon", "icons"],
  ["password protect pdf", "pdf-protect"],
  ["merge pdfs", "pdf-merge"],
  ["split pdf", "pdf-split"],
  ["split image into tiles", "split"],
  ["cut photo into 9 squares", "split"],
  ["instagram grid", "split"],
  ["slice image", "split"],
  ["sha256", "checksum"],
  ["resize to 50%", "resize", null, { percent: 50 }],
  ["1080 px wide", "resize", null, { width: 1080 }],
  ["gif frames", "animation"],
  ["black and white", "adjust"],
  ["png to ico", ["convert", "icons"]],
];
let failures = 0;
for (const [query, expected, notice, params] of cases) {
  const outcome = searchTools(query, registry);
  try {
    if (expected) {
      const want = [expected].flat();
      assert.deepEqual(top(query, want.length).sort(), [...want].sort(), `${query}: ${top(query, 4)}`);
    }
    if (notice) assert.match(outcome.notice ?? "", notice, `${query}: notice`);
    if (params) assert.deepEqual(first(query).params, params, `${query}: params`);
  } catch (e) {
    failures++;
    console.error("✗", e.message);
  }
}
assert.equal(distance("compres", "compress"), 1);
assert.equal(distance("wtaermark", "watermark"), 1);
// Empty searches list everything; nonsense lists nothing.
assert.equal(searchTools("", registry).results.length, registry.length);
assert.equal(searchTools("zzqxv", registry).results.length, 0);
// HEIC needs a platform codec: macOS opens and saves it, other platforms explain.
searchPlatform("other");
assert.match(searchTools("HEIC to JPG", registry).notice ?? "", /open and save on macOS today/);
assert.match(searchTools("png to heic", registry).notice ?? "", /on macOS today/);
searchPlatform("mac");
assert.equal(searchTools("HEIC to JPG", registry).notice, undefined);
assert.deepEqual(first("HEIC to JPG").params, { format: "jpeg" });
assert.equal(first("heic photos to pdf").tool.id, "images-pdf");
assert.equal(searchTools("png to heic", registry).notice, undefined);
assert.deepEqual(first("png to heic").params, { format: "heic" });
assert.deepEqual(first("jpg to heif").params, { format: "heic" });
if (failures) process.exit(1);
console.log(`${cases.length} search relevance checks passed.`);
