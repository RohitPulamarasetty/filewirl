import { readFile, stat } from "node:fs/promises";
import { resolve, dirname } from "node:path";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
const root = resolve(import.meta.dirname, "..");
const web = resolve(root, "website");
const html = await readFile(resolve(web, "index.html"), "utf8");
const css = await readFile(resolve(web, "styles.css"), "utf8");
const ids = new Set(
  [...html.matchAll(/\bid="([^"]+)"/g)].map((match) => match[1]),
);
let count = 0;
for (const [, value] of html.matchAll(/\b(?:src|href)="([^"]+)"/g)) {
  if (value === "#" || value.startsWith("https:")) continue;
  if (value.startsWith("#")) {
    assert(ids.has(value.slice(1)), `Broken anchor: ${value}`);
    continue;
  }
  assert(!value.includes(".."), `Unexpected asset traversal: ${value}`);
  assert((await stat(resolve(web, value))).isFile(), `Missing asset: ${value}`);
  count++;
}
for (const [, value] of css.matchAll(/url\(['"]?([^)'"\s]+)['"]?\)/g)) {
  if (value.startsWith("#")) {
    assert(ids.has(value.slice(1)), `Missing SVG paint server: ${value}`);
    continue;
  }
  assert(!value.startsWith("http"), `External CSS asset: ${value}`);
  assert(
    (await stat(resolve(web, value))).isFile(),
    `Missing CSS asset: ${value}`,
  );
  count++;
}
assert(html.includes('lang="en"'), "Document language is missing");
assert(html.includes("INTERACTIVE CONCEPT"), "Concept must be identified");
assert(
  html.includes("Copyright © 2026 Rohit Kumar Pulamarasetty."),
  "Copyright is missing",
);
console.log(
  `Website check passed: ${count} local asset references and all navigation anchors resolve.`,
);

const samples = JSON.parse(
  await readFile(resolve(web, "samples/manifest.json"), "utf8"),
);
for (const sample of [samples.source, ...Object.values(samples.actions)]) {
  assert(/^samples\/[a-z0-9.-]+$/.test(sample.path), "Unexpected sample path");
  const bytes = await readFile(resolve(web, sample.path));
  assert.equal(
    bytes.length,
    sample.bytes,
    `Incorrect sample size: ${sample.path}`,
  );
  assert.equal(
    createHash("sha256").update(bytes).digest("hex"),
    sample.sha256,
    `Sample changed: ${sample.path}`,
  );
}
assert(
  samples.actions.compress.bytes <= 100000,
  "Sample compression exceeds its advertised limit",
);
console.log("Verified sample output sizes, hashes and compression limit.");

const officialLogo = await readFile(resolve(root, "filewirl_logo.png"));
assert.equal(
  createHash("sha256").update(officialLogo).digest("hex"),
  "47321c79fe1cda5a9914d77319d841d17dc1927d8a163c01c7d932bb1157773f",
  "The supplied logo must remain byte-for-byte unchanged",
);
