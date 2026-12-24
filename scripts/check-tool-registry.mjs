// A new tool inherits the shared workspace only if its registry entry is complete.
// This check is the "tool definition" contract: required fields, unique ids, a known
// category, an icon the icon set can draw, and the accent colour its category maps to.
import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";

const root = new URL("../apps/studio/src/", import.meta.url);
const registry = JSON.parse(await readFile(new URL("toolRegistry.json", root), "utf8"));
const iconSource = await readFile(new URL("OperationIcon.svelte", root), "utf8");
const tokens = await readFile(new URL("../../../website/palette.css", root), "utf8");

const categories = ["images", "pdf", "documents", "presentations", "spreadsheets", "data", "archives", "audio", "video", "utilities"];
const problems = [];
const seen = new Set();
for (const tool of registry) {
  const where = tool.id ?? "(no id)";
  for (const key of ["id", "title", "description", "group", "category", "icon", "keywords"]) {
    if (typeof tool[key] !== "string" || !tool[key].trim()) problems.push(`${where}: missing ${key}`);
  }
  if (seen.has(tool.id)) problems.push(`${where}: duplicate id`);
  seen.add(tool.id);
  if (!Array.isArray(tool.categories) || !tool.categories.length) problems.push(`${where}: categories must list at least one`);
  for (const c of [tool.category, ...(tool.categories ?? [])]) if (!categories.includes(c)) problems.push(`${where}: unknown category ${c}`);
  if (!Array.isArray(tool.input_formats)) problems.push(`${where}: input_formats must be a list`);
  if (!iconSource.includes(`"${tool.icon}"`) && !iconSource.includes(`'${tool.icon}'`) && !iconSource.includes(tool.icon)) problems.push(`${where}: icon ${tool.icon} is not in the icon set`);
  if (tool.description && tool.description.length > 160) problems.push(`${where}: description is long for a card (${tool.description.length} characters)`);
}
for (const c of categories) if (!tokens.includes(`--cat-${c}:`)) problems.push(`no accent token --cat-${c}`);
assert.deepEqual(problems, []);
// The packaged-app test (Windows and Linux CI) finds its controls by these
// classes; a renamed one would only show up there, an hour later.
const packaged = await Promise.all(["test-desktop-ui.py", "desktop_new_tools.py"].map((f) => readFile(new URL(f, import.meta.url), "utf8")));
const wanted = [packaged[0].match(/^RUN = "(.+)"/m)[1], packaged[1].match(/^SETTINGS = .*querySelectorAll\('(.+?)'\)/m)[1]].flatMap((css) => [...css.matchAll(/\.([\w-]+)/g)].map((m) => m[1]));
const files = (await readdir(root, { recursive: true })).filter((f) => f.endsWith(".svelte"));
const markup = (await Promise.all(files.map((f) => readFile(new URL(f, root), "utf8")))).join("\n");
for (const name of wanted) assert.ok(new RegExp(`class="[^"]*\\b${name}\\b`).test(markup), `the packaged-app test looks for .${name}, which no screen uses`);
console.log(`${registry.length} tool definitions satisfy the workspace contract.`);
