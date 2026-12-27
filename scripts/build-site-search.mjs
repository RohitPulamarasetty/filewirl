// The website searches with the app's own engine and tool list. This bundles
// apps/studio/src/search.ts and toolRegistry.json into website/search.js, so
// the same request finds the same tools in both.
//   node scripts/build-site-search.mjs [--check]
import { readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { rolldown } from "../apps/studio/node_modules/rolldown/dist/index.mjs";

const root = resolve(import.meta.dirname, "..");
const target = resolve(root, "website/search.js");
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const tools = registry.map(({ id, title, description, group, category, keywords, input_formats }) => ({ id, title, description, group, category, keywords, input_formats }));
const entry = "\0site-search";
const bundle = await rolldown({
  input: entry,
  plugins: [{
    name: "site-search",
    resolveId: (id) => (id === entry ? id : null),
    load: (id) => id === entry ? `import { searchTools, highlight, highlightTerms } from ${JSON.stringify(resolve(root, "apps/studio/src/search.ts"))};
const tools = ${JSON.stringify(tools)};
let listed = tools;
/** Only the tools this site lists; the rest arrive with a later version. */
export function only(ids) { const wanted = new Set(ids); listed = tools.filter((t) => wanted.has(t.id)); }
export function search(query) { const { results, notice, confidence, suggestions } = searchTools(query, listed); return { ids: results.map((r) => r.tool.id), notes: Object.fromEntries(results.filter((r) => r.summary).map((r) => [r.tool.id, r.summary])), notice, confidence, suggestions }; }
export { highlight, highlightTerms };` : null,
  }],
});
const { output } = await bundle.generate({ format: "esm", minify: true });
await bundle.close();
const made = `// Built by scripts/build-site-search.mjs from the app's search. Do not edit.\n${output[0].code.trim()}\n`;
if (process.argv.includes("--check")) {
  if ((await readFile(target, "utf8").catch(() => "")) !== made) {
    console.error("website/search.js is out of date: run node scripts/build-site-search.mjs");
    process.exit(1);
  }
  console.log("✓ The website searches with the app's engine and tool list");
} else {
  await writeFile(target, made);
  console.log(`website/search.js: ${(made.length / 1024).toFixed(0)} KB`);
}
