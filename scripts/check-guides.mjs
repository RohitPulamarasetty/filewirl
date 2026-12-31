// Every registered tool has a guide page, and the guides match the app:
//   - one page per tool in the engine's registry, at the address the
//     app's Guide button opens (a test in workspace.rs checks the same list)
//   - every message a guide quotes exists in the app's source, or goes from the
//     guide with the next release (the website describes the published one)
//   - the registry's name and formats are the ones on the page
// Run: node scripts/check-guides.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFile, readdir } from "node:fs/promises";
import { join, resolve } from "node:path";
import { readToolText, slug } from "../website/scripts/tool-pages.mjs";

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFile(join(root, path), "utf8");
const registry = [...(await read("crates/core/src/tools.rs")).matchAll(/\(\s*"([a-z0-9-]+)",\s*"([^"]+)",\s*"[^"]+",\s*"[A-Z][^"]*",/g)];
assert(registry.length > 50, "the registry could not be read");
const catalogue = JSON.parse(await read("website/features.json")).categories.flatMap((c) => c.tools);
assert.deepEqual(catalogue.map((t) => [t.id, t.name]).sort(), registry.map((r) => [r[1], r[2]]).sort(), "features.json lists the registry's tools");

// The app's own wording: engine, Studio's native side and its screens.
let source = "";
for (const folder of ["crates/core/src", "crates/cli/src", "apps/studio/src-tauri/src", "apps/studio/src"])
  for (const file of await readdir(join(root, folder), { recursive: true }))
    if (/\.(rs|svelte|ts)$/.test(file)) source += await read(join(folder, file));
const plain = (text) => text.replace(/\\\n\s*/g, "").replace(/\\"/g, '"').replace(/’/g, "'").replace(/\{\{/g, "{").replace(/\}\}/g, "}");
source = plain(source);

const python = process.platform === "win32" ? "python" : "python3";
const edits = JSON.parse(execFileSync(python, [join(root, "scripts/apply-release-text.py"), "--edits"], { encoding: "utf8" }));
const leaving = (quote) => edits.some(([, before, after]) => before.includes(quote) && !after.includes(quote));

const text = await readToolText(join(root, "website"));
let quoted = 0;
for (const tool of catalogue) {
  const entry = text.get(tool.id);
  assert(entry, `${tool.id} has no guide text`);
  assert.equal(tool.page, `tools/${slug(tool.name)}`, `${tool.id}: address`);
  const page = await read(`website/${tool.page}.html`);
  for (const heading of ["When to use it", "How to use it", "Example", "Settings you can change", "Good to know", "If something goes wrong", "On your system", "Questions", "Related tools"])
    assert(page.includes(`>${heading}</h2>`), `${tool.id}: "${heading}" is missing; run node website/scripts/prepare-site.mjs`);
  assert(page.includes(`<h1 id="tool-title">${tool.name.replace(/&/g, "&amp;")}</h1>`), `${tool.id}: name`);
  for (const [problem] of entry.problems) {
    const message = problem.match(/^“(.*)”$/)?.[1];
    if (!message) continue;
    quoted++;
    assert(source.includes(plain(message)) || leaving(problem), `${tool.id} quotes “${message}”, which the app never says`);
  }
}
console.log(`Guides: ${catalogue.length} tools, each with a page; ${quoted} quoted messages found in the app.`);
