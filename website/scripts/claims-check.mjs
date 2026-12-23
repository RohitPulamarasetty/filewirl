// What the built site says must match the app and the published release: tool
// counts from the app's registry, version and installer links from
// downloads.json, nothing from unreleased work, working internal links, icons
// of the declared sizes, honest comparison pages and a sound keyword map.
//   node scripts/claims-check.mjs
import { releasedTools } from "./released-tools.mjs";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, readdir, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const web = resolve(import.meta.dirname, "..");
const root = resolve(web, "..");
const json = async (file) => JSON.parse(await readFile(file, "utf8"));
const registry = await releasedTools(root);
const downloads = await json(join(web, "downloads.json"));
const catalogue = await json(join(web, "features.json"));
const artifacts = downloads.platforms.flatMap((p) => p.artifacts).filter((a) => a.verified);
const version = artifacts[0].version;
const releaseCapabilities = await json(join(web, "release-capabilities.json"));
const origin = (await json(join(web, "site-config.json"))).origin;
const temp = await mkdtemp(join(tmpdir(), "filewirl-claims-"));
const dist = join(temp, "site");
const problems = [];
const bad = (where, what) => problems.push(`${where}: ${what}`);
try {
  const heicPlatforms = releaseCapabilities[version]?.imageFormats?.heic;
  if (!Array.isArray(heicPlatforms) || !heicPlatforms.length || heicPlatforms.some((p) => !["macOS", "Windows", "Linux"].includes(p))) {
    bad("release-capabilities.json", `verified HEIC platform support is missing for ${version}`);
  }
  execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "", SITE_URL: "" }, stdio: "pipe" });
  const files = (await readdir(dist, { recursive: true })).filter((f) => f.endsWith(".html")).map((f) => f.replaceAll("\\", "/"));
  const pages = new Map(await Promise.all(files.map(async (f) => [f, await readFile(join(dist, f), "utf8")])));
  const llms = await readFile(join(dist, "llms.txt"), "utf8");
  // Versions that have release notes but no published installer, and the tools
  // only they have, must not appear anywhere on the site.
  const older = (a, b) => a.split(".").map(Number).reduce((r, n, i) => r || n - Number(b.split(".")[i]), 0) < 0;
  const ahead = (await readdir(join(root, "docs"))).map((f) => f.match(/^release-notes-(\d+\.\d+\.\d+)\.md$/)?.[1]).filter((v) => v && older(version, v));
  const literal = (t) => new RegExp(t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "i");
  const listed = new Set(registry.map((t) => t.id));
  const hidden = (await json(join(root, "apps/studio/src/toolRegistry.json"))).filter((t) => !listed.has(t.id)).map((t) => literal(t.title));
  const changelog = pages.get("changelog.html");
  if (!changelog.includes(`Version ${version},`)) bad("changelog", `no entry for the published release ${version}`);

  // A reference page for a tool that is not out yet says so, and may name it.
  const announced = (file, html) => file.startsWith("tools/") && html.includes('class="tool-soon"');
  for (const [file, html] of [...pages, ["llms.txt", llms]]) {
    if (announced(file, html)) continue;
    const text = html.replace(/<script[\s\S]*?<\/script>|<svg[\s\S]*?<\/svg>/g, " ").replace(/<[^>]+>/g, " ");
    // Unreleased work must not be advertised.
    const before08 = older(version, "0.8.0") ? [/libheif/i, /Media Foundation/i, /FFmpeg you have installed|installed FFmpeg/i, /--allow-edit/i] : [];
    for (const term of [...before08, /after 0\.\d\.\d/i, ...ahead.map((v) => new RegExp(`\\b${v.replaceAll(".", "\\.")}\\b`)), ...hidden])
      // The one exception: directory cards labelled as not yet released.
      if (term.test(html.replace(/<li class="tool-card[^"]*" data-tool="[^"]+" data-status="upcoming"[\s\S]*?<\/li>/g, ""))) bad(file, `mentions unreleased work: ${term}`);
    // Versions named as Filewirl's own.
    if (file !== "changelog.html")
      for (const [, named] of text.matchAll(/(?:Filewirl|version) (\d+\.\d+\.\d+)/gi)) if (named !== version) bad(file, `names version ${named}, published is ${version}`);
    for (const [, count] of text.matchAll(/\b(\d+) tools (?:in the app|that process)/g)) if (Number(count) !== registry.length) bad(file, `claims ${count} tools, the app has ${registry.length}`);
    for (const [link] of html.matchAll(/https:\/\/github\.com\/[^"' )]+\/releases\/download\/[^"' )]+/g))
      if (!artifacts.some((a) => a.url === link)) bad(file, `installer link not in downloads.json: ${link}`);
  }

  // Tool directory: exactly the registry, once each.
  const features = pages.get("features.html");
  const docs = pages.get("docs.html");
  const expectedHeic = heicPlatforms?.length === 3 ? "HEIC" : `HEIC (${heicPlatforms?.join(", ")} only)`;
  if (!docs.includes(expectedHeic)) bad("docs.html", `format table lacks release-verified ${expectedHeic} support`);
  const cards = [...features.matchAll(/class="tool-card(?: has-guide)?" data-tool="([^"]+)" data-status="([^"]+)"/g)];
  const byStatus = (status) => cards.filter((m) => m[2] === status).map((m) => m[1]).sort();
  const everything = JSON.parse(await readFile(resolve(import.meta.dirname, "../../apps/studio/src/toolRegistry.json"), "utf8"));
  const released = new Set(registry.map((t) => t.id));
  assert.deepEqual(byStatus("source"), [...released].sort(), "features page offers exactly the released tools");
  assert.deepEqual(byStatus("upcoming"), everything.map((t) => t.id).filter((id) => !released.has(id)).sort(), "unreleased tools are listed only as upcoming");
  for (const category of catalogue.categories)
    for (const tool of category.tools)
      if (tool.guide) {
        assert(pages.has(`${tool.guide}.html`), `Guide for ${tool.id} must be published`);
        assert(features.includes(`href="/${tool.guide}" aria-label="Read the ${tool.name} guide"`), `Static card for ${tool.id} must link to its guide`);
      }
  assert(features.includes(`All tools<small>${registry.length}</small>`), "the All tools chip must show the registry count");

  // Internal links and fragments in the built site. /download#system is read by download.js.
  for (const [file, html] of pages)
    for (const [, href] of html.matchAll(/<a\b[^>]*?\bhref="(\/[^"]*)"/g)) {
      const url = new URL(href.replaceAll("&amp;", "&"), origin);
      const name = url.pathname === "/" ? "index.html" : /\.\w+$/.test(url.pathname) ? url.pathname.slice(1) : `${url.pathname.slice(1)}.html`;
      if (!(await stat(join(dist, name)).then(() => true, () => false))) bad(file, `broken link ${href}`);
      else if (url.hash && name !== "download.html" && !pages.get(name)?.includes(`id="${url.hash.slice(1)}"`)) bad(file, `broken anchor ${href}`);
    }

  // Structured data agrees with the release.
  for (const [file, html] of pages) {
    if (file === "404.html") continue;
    const graph = JSON.parse(html.match(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/)[1])["@graph"];
    const app = graph.find((n) => n["@type"] === "SoftwareApplication");
    if (app.softwareVersion !== version) bad(file, `structured data version ${app.softwareVersion}`);
    for (const type of ["Organization", "WebSite"]) if (!graph.some((n) => n["@type"] === type)) bad(file, `no ${type}`);
    if (graph.some((n) => n.aggregateRating || n.review)) bad(file, "ratings or reviews must not be invented");
  }

  // Icons: present, and the PNGs are the size they claim.
  for (const [name, size] of [["assets/filewirl-48.png", 48], ["assets/filewirl-96.png", 96], ["assets/filewirl-192.png", 192], ["assets/filewirl-512.png", 512], ["apple-touch-icon.png", 180], ["assets/favicon-96.png", 96], ["assets/icon-192.png", 192], ["assets/icon-512.png", 512]]) {
    const bytes = await readFile(join(dist, name));
    if (bytes.readUInt32BE(16) !== size || bytes.readUInt32BE(20) !== size) bad(name, `is not ${size}x${size}`);
  }
  assert.equal((await readFile(join(dist, "favicon.ico"))).readUInt16LE(2), 1, "favicon.ico is an icon file");
  for (const icon of (await json(join(dist, "site.webmanifest"))).icons) await stat(join(dist, icon.src.slice(1)));

  // Comparison pages cite their sources with a date and use no other pictures.
  const { checked } = await json(join(web, "pages.json"));
  for (const [file, html] of pages)
    if (/^(filewirl-vs-|offline-file)/.test(file)) {
      if (!html.includes(">Sources</h2>") || !html.includes(checked)) bad(file, "sources or check date missing");
      for (const [, src] of html.matchAll(/<img[^>]*?src="([^"]+)"/g)) if (!/^\/?assets\//.test(src)) bad(file, `foreign image ${src}`);
    }

  // Keyword map: at least 200 unique queries, each pointing at a page that exists.
  const map = await readFile(join(root, "docs/upgrade/keyword-map.md"), "utf8");
  const rows = [...map.matchAll(/^\| ([^|]+) \| [^|]+ \| (\/[a-z0-9-]*) \|/gm)].map((m) => [m[1].trim(), m[2]]);
  assert(rows.length >= 200, `keyword map has ${rows.length} queries`);
  assert.equal(new Set(rows.map((r) => r[0].toLowerCase())).size, rows.length, "keyword map queries must be unique");
  for (const [query, path] of rows) if (!pages.has(path === "/" ? "index.html" : `${path.slice(1)}.html`)) bad("keyword map", `${query} points at ${path}`);
} finally {
  await rm(temp, { recursive: true, force: true });
}
assert.deepEqual(problems, []);
console.log(`Claims: version ${version}, ${registry.length} tools, installer links, internal links, structured data, icons, comparison sources and the keyword map agree.`);
