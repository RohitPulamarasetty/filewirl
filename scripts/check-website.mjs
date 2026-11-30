import { readFile, stat } from "node:fs/promises";
import { resolve, dirname } from "node:path";
import assert from "node:assert/strict";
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
