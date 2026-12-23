// The website and the repository documents must describe the published release
// (website/downloads.json) and keep unreleased work apart from it. Tool counts
// come from the app's registry and website/upcoming-tools.json, so adding a tool
// needs no edit here.
//   node scripts/check-release-claims.mjs
// Needs the published release's git tag (CI checks out with fetch-depth: 0).
import { execFileSync } from "node:child_process";
import { readFile, readdir } from "node:fs/promises";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const read = (file) => readFile(join(root, file), "utf8");
const json = async (file) => JSON.parse(await read(file));
const problems = [];
const bad = (where, what) => problems.push(`${where}: ${what}`);

const parts = (v) => v.split(".").map(Number);
const newer = (a, b) => {
  const [x, y] = [parts(a), parts(b)];
  const i = x.findIndex((n, k) => n !== y[k]);
  return i >= 0 && x[i] > y[i];
};

const registry = await json("apps/studio/src/toolRegistry.json");
const upcoming = await json("website/upcoming-tools.json");
const published = (await json("website/downloads.json")).platforms[0].artifacts[0].version;
const ids = new Set(registry.map((t) => t.id));
const pending = Object.entries(upcoming).filter(([v]) => newer(v, published));
const hidden = new Set(pending.flatMap(([, list]) => list));
for (const id of hidden) if (!ids.has(id)) bad("website/upcoming-tools.json", `${id} is not in the tool registry`);
const released = registry.filter((t) => !hidden.has(t.id));
/** How many tools a version has: the released ones plus those upcoming up to it. */
const total = (version) => released.length + pending.filter(([v]) => !newer(v, version)).reduce((n, [, list]) => n + list.length, 0);

// The released set is exactly what the published tag's registry holds, so a new
// tool that nobody listed as upcoming cannot be advertised.
try {
  const tagged = JSON.parse(execFileSync("git", ["show", `v${published}:apps/studio/src/toolRegistry.json`], { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }));
  const then = new Set(tagged.map((t) => t.id));
  for (const t of released) if (!then.has(t.id)) bad("website/upcoming-tools.json", `${t.id} is not in ${published}; list it under the version that will ship it`);
  for (const id of then) if (hidden.has(id) || !ids.has(id)) bad("tool registry", `${id} is in ${published} but is now listed as upcoming or missing`);
} catch {
  bad("git", `cannot read the tool registry at tag v${published} (fetch tags)`);
}

// Features other than tools that arrived after a version.
const FEATURES = { "0.8.0": [/libheif/i, /Media Foundation/i, /installed FFmpeg|FFmpeg you have installed/i, /--allow-edit/] };
const titles = (list) => list.map((id) => registry.find((t) => t.id === id)?.title).filter(Boolean);
const unreleased = [
  ...Object.entries(FEATURES).filter(([v]) => newer(v, published)).flatMap(([, list]) => list),
  ...titles([...hidden]).map((t) => new RegExp(t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "i")),
];

const UNRELEASED = /not (yet )?(been )?(released|published)|unreleased|unpublished|upcoming|coming later/i;
/** Lines outside sections whose heading says the content is not released. */
function releasedLines(text) {
  const out = [];
  let hiddenAt = 0;
  for (const [i, line] of text.split("\n").entries()) {
    const heading = line.match(/^(#{1,6}) /);
    if (heading && (!hiddenAt || heading[1].length <= hiddenAt)) hiddenAt = UNRELEASED.test(line) ? heading[1].length : 0;
    if (!hiddenAt) out.push([i + 1, line]);
  }
  return out;
}

// 1. Tool totals. A number of 50 or more before "tools" is a claim about the
// whole app: it must be the released total, or the total of the version that the
// line, its changelog heading or its release-notes file names.
const docs = (await readdir(join(root, "docs"))).map((f) => f.match(/^release-notes-(\d+\.\d+\.\d+)\.md$/)?.[1]).filter(Boolean);
const notes = docs.filter((v) => !newer(published, v));
const site = (await readdir(join(root, "website"))).filter((f) => /\.html$|^(llms\.txt|pages\.json|guides\.json|features\.json)$/.test(f));
const counted = ["README.md", "CHANGELOG.md", "docs/installation.md", "docs/capability-matrix.md", "docs/platform-compatibility.md", ...notes.map((v) => `docs/release-notes-${v}.md`), ...site.map((f) => `website/${f}`)];
for (const file of counted) {
  let section = file.match(/release-notes-(\d+\.\d+\.\d+)/)?.[1];
  for (const [i, line] of (await read(file)).split("\n").entries()) {
    if (file === "CHANGELOG.md") section = line.match(/^##+ \[?(\d+\.\d+\.\d+)/)?.[1] ?? section;
    // What an earlier release had stays true in its own section.
    if (file === "CHANGELOG.md" && section && newer(published, section)) continue;
    const named = file.startsWith("website/") ? [] : [...(line.match(/\d+\.\d+\.\d+/g) ?? []), ...(section ? [section] : [])];
    const allowed = new Set([released.length, ...named.filter((v) => newer(v, published)).map(total)]);
    for (const [, n] of line.matchAll(/\b(\d{2,4})(?:\/\d+)? (?:file )?tools\b/gi))
      if (Number(n) >= 50 && !allowed.has(Number(n))) bad(`${file}:${i + 1}`, `says ${n} tools, expected ${[...allowed].join(" or ")}`);
  }
}

// 2. User documents describe the published release outside marked sections.
for (const file of ["README.md", "docs/installation.md"])
  for (const [n, line] of releasedLines(await read(file))) {
    for (const term of unreleased) if (term.test(line)) bad(`${file}:${n}`, `describes unreleased work (${term}) outside a "not released" section`);
    for (const [, v] of line.matchAll(/(?:Filewirl |version |releases\/(?:tag|download)\/v)(\d+\.\d+\.\d+)/g))
      if (v !== published) bad(`${file}:${n}`, `names ${v}; the published release is ${published}`);
  }

// 3. The matrix and the changelog say which release is published.
for (const file of ["docs/capability-matrix.md", "CHANGELOG.md"])
  if (!(await read(file)).includes(`published release is ${published}`)) bad(file, `must say "published release is ${published}"`);

// 4. Every newer version has release notes marked as not published, and the
// notes of each upcoming version name its tools. The mark goes once published.
const STATUS = /^> \*\*Status:\*\*.*not (released|published)/m;
for (const v of new Set([...notes, ...pending.map(([v]) => v)])) {
  const file = `docs/release-notes-${v}.md`;
  const text = await read(file).catch(() => null);
  if (text === null) {
    bad(file, "missing");
    continue;
  }
  if (newer(v, published) !== STATUS.test(text)) bad(file, newer(v, published) ? 'needs a "> **Status:** not published" line' : "is published; remove the status line");
  for (const title of titles(upcoming[v] ?? [])) if (newer(v, published) && !text.includes(title)) bad(file, `does not name the upcoming tool "${title}"`);
  if (newer(v, published) && !(await read("CHANGELOG.md")).includes(v)) bad("CHANGELOG.md", `has no entry for ${v}`);
}

// 5. Wording that waits for a release still matches the files it will change,
// and once that release is out, nothing calls it unreleased.
try {
  execFileSync("python3", ["scripts/apply-release-text.py", "--check"], { cwd: root, stdio: ["ignore", "ignore", "pipe"] });
} catch (error) {
  bad("scripts/release_text", error.stderr.toString().trim());
}
if (!newer("0.8.0", published))
  for (const file of ["README.md", "docs/installation.md", "docs/capability-matrix.md", "docs/roadmap.md", `docs/release-notes-${published}.md`, "CHANGELOG.md", ...site.map((f) => `website/${f}`)])
    for (const [i, line] of (await read(file)).split("\n").entries())
      if (/not (yet )?(been )?(released|published)|unreleased (source|work)|unpublished/i.test(line)) bad(`${file}:${i + 1}`, `still calls ${published} unreleased`);

if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`Release claims: published ${published} with ${released.length} tools; ${hidden.size} upcoming; documents and website agree.`);
