import { releasedTools } from "../website/scripts/released-tools.mjs";
import { readFile, stat } from "node:fs/promises";
import { resolve } from "node:path";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
const root = resolve(import.meta.dirname, ".."),
  web = resolve(root, "website");
const guides = JSON.parse(await readFile(resolve(web, "guides.json"), "utf8")).guides;
const content = JSON.parse(await readFile(resolve(web, "pages.json"), "utf8")).pages;
const pages = ["index.html", "features.html", "download.html", "about.html", "privacy.html", "blog.html", ...[...guides, ...content].map((g) => `${g.slug}.html`)];
const contents = new Map(
  await Promise.all(
    pages.map(async (page) => [
      page,
      await readFile(resolve(web, page), "utf8"),
    ]),
  ),
);
const ids = (html) =>
  new Set([...html.matchAll(/\bid="([^"]+)"/g)].map((m) => m[1]));
let count = 0;
for (const [page, html] of contents) {
  assert(html.includes('lang="en"'));
  assert(html.includes("Copyright © 2026 Rohit Kumar Pulamarasetty."));
  assert(
    html.search(/src="\/?theme\.js"/) < html.search(/href="\/?styles\.css"/),
    "Appearance must run before CSS",
  );
  assert(html.includes('class="theme-toggle"'), "Appearance control missing");
  const all = [...html.matchAll(/\bid="([^"]+)"/g)].map((m) => m[1]);
  assert.equal(all.length, new Set(all).size, `Duplicate ids in ${page}`);
  for (const [, value] of html.matchAll(/\b(?:src|href)="([^"]+)"/g)) {
    if (value.startsWith("https:") || value.startsWith("mailto:")) continue;
    const url = new URL(value, `https://filewirl.invalid/${page}`);
    assert.equal(url.origin, "https://filewirl.invalid");
    assert(!value.includes(".."));
    // Public pages use clean URLs; never link to the .html files directly.
    assert(!/\.html(?:[#?]|$)/.test(value), `Use a clean URL instead of ${value}`);
    const clean = url.pathname === "/" ? "index.html" : /\.[a-z0-9]+$/.test(url.pathname) ? url.pathname.slice(1) : `${url.pathname.slice(1)}.html`;
    const path = url.pathname === "/" && !value.startsWith("/") ? page : clean;
    assert((await stat(resolve(web, path))).isFile(), `Missing ${value}`);
    if (url.hash) {
      const target = contents.get(path);
      assert(
        target && ids(target).has(url.hash.slice(1)),
        `Broken anchor ${value}`,
      );
    }
    count++;
  }
  // Responsive screenshot sets must exist for both appearances.
  for (const [, set] of html.matchAll(/\bsrcset="([^"]+)"/g))
    for (const candidate of set.split(",")) {
      const path = candidate.trim().split(/\s+/)[0];
      assert((await stat(resolve(web, path.replace(/^\//, "")))).isFile(), `Missing ${path}`);
      count++;
    }
  for (const picture of html.match(/<picture>[\s\S]*?<\/picture>/g) ?? []) {
    assert(/<source data-scheme="dark" media="\(prefers-color-scheme: dark\)"/.test(picture), "Dark screenshot source missing");
    assert(/<source data-scheme="light" media="\(prefers-color-scheme: light\)"/.test(picture), "Light screenshot source missing");
    assert(/<img [^>]*alt="[^"]+"/.test(picture), "Screenshot needs alt text");
    assert(picture.includes("-dark") && picture.includes("-light"));
  }
}
const html = contents.get("index.html");
assert(html.includes("All your file tools."));
assert(html.includes("prepared outputs"));
assert((await stat(resolve(web, "palette.css"))).isFile());
assert(html.includes("demo-window") && html.includes("preview-info"));
const shots = JSON.parse(await readFile(resolve(web, "assets/shots/manifest.json"), "utf8"));
assert.equal(shots.schema, 1);
assert(/real Filewirl Studio/i.test(shots.what) && (shots.native === true || /simulated/.test(shots.what)), "Screenshots must be labelled honestly");
for (const shot of shots.shots)
  for (const theme of ["light", "dark"])
    for (const size of ["", "-1600"])
      assert((await stat(resolve(web, `assets/shots/studio-${shot.name}-${theme}${size}.webp`))).isFile());
assert(!html.includes('class="demo-footnote"'));
for (const [, url] of (
  await readFile(resolve(web, "styles.css"), "utf8")
).matchAll(/url\(['"]?([^)'"\s]+)['"]?\)/g)) {
  if (url.startsWith("#")) continue;
  assert(!url.startsWith("http"));
  assert((await stat(resolve(web, url))).isFile());
  count++;
}
const registry = JSON.parse(
  await readFile(resolve(web, "features.json"), "utf8"),
);
assert.equal(registry.schema, 1);
const app = await releasedTools(root);
assert.equal(registry.categories.length, 9);
// Every tool has an entry; those no published release has are marked upcoming.
const everyTool = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8")).map((t) => t.id);
const directory = registry.categories.flatMap((c) => c.tools);
const withStatus = (upcoming) => directory.filter((t) => (t.status === "upcoming") === upcoming).map((t) => t.id).sort();
const released = app.map((t) => t.id);
assert.deepEqual(withStatus(false), [...released].sort(), "The public tool directory must offer exactly the released tools");
assert.deepEqual(withStatus(true), everyTool.filter((id) => !released.includes(id)).sort(), "Every other tool must be marked upcoming");
const names = new Set();
for (const category of registry.categories) {
  assert(category.name && category.summary && category.tools.length);
  for (const tool of category.tools) {
    assert(!names.has(tool.id), "Duplicate feature");
    names.add(tool.id);
    assert(registry.statuses[tool.status]);
    assert(tool.name && tool.description);
  }
}
const downloads = JSON.parse(
  await readFile(resolve(web, "downloads.json"), "utf8"),
);
assert.deepEqual(
  downloads.platforms.map((p) => p.id),
  ["macos", "windows", "linux"],
);
assert.equal(
  downloads.source_archive,
  "https://github.com/RohitPulamarasetty/filewirl/archive/refs/heads/main.zip",
);
for (const platform of downloads.platforms) {
  assert((await stat(resolve(web, platform.icon))).isFile());
  for (const a of platform.artifacts) {
    assert(a.verified === true);
    assert(
      /^https:\/\/github\.com\/RohitPulamarasetty\/filewirl\/releases\/download\/.+/.test(
        a.url,
      ),
    );
    assert(/^[a-f0-9]{64}$/.test(a.sha256));
    assert(a.version);
    assert(Number.isSafeInteger(a.bytes) && a.bytes > 0);
    assert(a.format && a.architecture);
    const extensions = {
      macos: /\.dmg$/,
      windows: /\.(exe|msi)$/,
      linux: /\.(AppImage|deb|rpm|tar\.gz)$/,
    };
    assert(
      extensions[platform.id].test(a.url),
      "Download must be a platform installer",
    );
  }
}
// One command per system, each tied by checksum to what the download page lists.
const installer = await readFile(resolve(web, "install.sh"), "utf8");
const scriptDigest = createHash("sha256").update(installer).digest("hex");
const listed = JSON.parse(await readFile(resolve(web, "downloads.json"), "utf8")).platforms;
// Pages that name the current version must match the release the download page lists.
const current = listed[0].artifacts[0].version;
// Older versions: full releases only, newest first, each with its own installers for every system it lists.
{
  const number = (v) => v.split(".").map(Number), before = (a, b) => { const i = number(a).findIndex((n, k) => n !== number(b)[k]); return i >= 0 && number(a)[i] < number(b)[i]; };
  let last = current;
  for (const r of downloads.older) {
    assert(before(r.version, last), `older versions are out of order at ${r.version}`);
    last = r.version;
    for (const [system, files] of Object.entries(r.platforms)) for (const a of files)
      assert(["macos", "windows", "linux"].includes(system) && a.version === r.version && /^[a-f0-9]{64}$/.test(a.sha256) && a.bytes > 0 && a.url.startsWith(`https://github.com/RohitPulamarasetty/filewirl/releases/download/v${r.version}/`), `older version ${r.version}: ${a.url}`);
  }
}
for (const page of ["index.html", "download.html", "about.html"]) {
  const html = await readFile(resolve(web, page), "utf8");
  assert(html.includes(`"softwareVersion":"${current}"`), `${page} names a different version than downloads.json (${current}); run scripts/make-downloads-json.py <tag>`);
}
const readme = await readFile(resolve(web, "../README.md"), "utf8");
assert(["is a preview", "is available"].some((status) => readme.includes(`Filewirl ${current} ${status}`)), "README.md names a different version than downloads.json");
for (const platform of listed) {
  const { heading, command } = platform.quick;
  assert.equal(heading, "Install Filewirl");
  assert(!/\|\s*(ba)?sh\b|\biex\b|Invoke-Expression|--no-quarantine|xattr|Unblock-File|ExecutionPolicy/i.test(command), `${platform.id}: unsafe install command`);
  for (const guide of ["../README.md", "../docs/installation.md"]) {
    assert((await readFile(resolve(web, guide), "utf8")).includes(command), `${guide} is missing the ${platform.id} command`);
  }
  if (platform.id === "windows") {
    const [artifact] = platform.artifacts;
    assert(command.includes(artifact.url) && command.includes(artifact.sha256), "windows command is out of date");
    continue;
  }
  assert(command.includes("https://filewirl.app/install.sh") && command.includes(scriptDigest), `${platform.id}: command does not match install.sh; run scripts/make-downloads-json.py --sync`);
  for (const artifact of platform.artifacts) {
    assert(installer.includes(artifact.url.split("/").pop()) && installer.includes(artifact.sha256), `install.sh is missing ${artifact.format}`);
  }
}
const samples = JSON.parse(
  await readFile(resolve(web, "samples/manifest.json"), "utf8"),
);
for (const sample of [samples.source, ...Object.values(samples.actions)]) {
  assert(/^samples\/[a-z0-9.-]+$/.test(sample.path));
  const bytes = await readFile(resolve(web, sample.path));
  assert.equal(bytes.length, sample.bytes);
  assert.equal(createHash("sha256").update(bytes).digest("hex"), sample.sha256);
}
assert(samples.actions.compress.bytes <= 100000);
assert.equal(
  createHash("sha256")
    .update(await readFile(resolve(root, "assets/brand/filewirl-logo-source.png")))
    .digest("hex"),
  "a33c16e81f252f027c095b4e94c1ce6c4d911aaf514966c720da3af6335ce16a",
);
console.log(
  `Website checked: ${pages.length} pages, ${count} asset/navigation references, ${names.size} unique tools, release registry, sample sizes/hashes and unchanged official logo.`,
);
