// Static SEO, answer-engine and page-quality audit of the website sources.
//
// It reads only files (no browser, no network) and fails on the things that
// quietly cost search visibility: title and description length, a missing or
// wrong canonical, hreflang, images without alt text or dimensions, headings
// out of order, orphan pages, thin or copied page text, crawl rules, and
// sitemap or llms.txt entries that do not match the pages.
import assert from "node:assert/strict";
import { readPosts } from "../website/scripts/blog.mjs";
import { readFile, stat } from "node:fs/promises";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const web = join(root, "website");
const read = (name) => readFile(join(web, name), "utf8");
const config = JSON.parse(await read("site-config.json"));
const origin = new URL(config.origin).origin;
const { guides } = JSON.parse(await read("guides.json"));
const content = JSON.parse(await read("pages.json")).pages;
const posts = await readPosts(web);
const pages = [
  ["index.html", "/"],
  ["features.html", "/features"],
  ["download.html", "/download"],
  ["about.html", "/about"],
  ["privacy.html", "/privacy"],
  ...guides.map((g) => [`${g.slug}.html`, `/${g.slug}`]),
  ...content.map((g) => [`${g.slug}.html`, `/${g.slug}`]),
  // One reference page per tool.
  ...JSON.parse(await read("features.json")).categories.flatMap((c) => c.tools).map((t) => t.name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "")).map((s) => [`tools/${s}.html`, `/tools/${s}`]),
  ["blog.html", "/blog"],
  ...posts.map((p) => [`blog/${p.slug}.html`, `/blog/${p.slug}`]),
];
const plain = (html) =>
  html
    .replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/&amp;/g, "&")
    .replace(/&[a-z#0-9]+;/g, " ")
    .replace(/\s+/g, " ")
    .trim();

/** Pixel size of a PNG, JPEG or WebP file, from its header. */
function dimensions(bytes, name) {
  if (bytes.subarray(1, 4).toString() === "PNG") return [bytes.readUInt32BE(16), bytes.readUInt32BE(20)];
  if (bytes.subarray(0, 4).toString() === "RIFF" && bytes.subarray(8, 12).toString() === "WEBP") {
    const kind = bytes.subarray(12, 16).toString();
    if (kind === "VP8X") return [1 + bytes.readUIntLE(24, 3), 1 + bytes.readUIntLE(27, 3)];
    if (kind === "VP8L") {
      const bits = bytes.readUInt32LE(21);
      return [1 + (bits & 0x3fff), 1 + ((bits >> 14) & 0x3fff)];
    }
    if (kind === "VP8 ") return [bytes.readUInt16LE(26) & 0x3fff, bytes.readUInt16LE(28) & 0x3fff];
  }
  if (bytes[0] === 0xff && bytes[1] === 0xd8) {
    let at = 2;
    while (at < bytes.length) {
      if (bytes[at] !== 0xff) throw Error(`${name}: bad JPEG`);
      const marker = bytes[at + 1];
      if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) return [bytes.readUInt16BE(at + 7), bytes.readUInt16BE(at + 5)];
      at += 2 + bytes.readUInt16BE(at + 2);
    }
  }
  return null;
}

const inbound = new Map(pages.map(([, path]) => [path, new Set()]));
const sentences = new Map();
let images = 0;
for (const [file, path] of pages) {
  const html = await read(file);
  const where = file;
  // Head: title, description, canonical, robots, language, no hreflang.
  const title = html.match(/<title>([^<]*)<\/title>/)?.[1];
  const description = html.match(/<meta\s+name="description"\s+content="([^"]*)"/)?.[1];
  assert(title && description, `${where}: title and description`);
  assert(title.replace(/&amp;/g, "&").length >= 15 && title.replace(/&amp;/g, "&").length <= 65, `${where}: title is ${title.length} characters`);
  assert(description.length >= 70 && description.length <= 160, `${where}: description is ${description.length} characters`);
  assert.equal((html.match(/<link rel="canonical"/g) ?? []).length, 1, `${where}: exactly one canonical`);
  assert(html.includes(`<link rel="canonical" href="${origin + path}" />`), `${where}: canonical must be ${origin + path}`);
  assert(!/hreflang/.test(html), `${where}: the site is English only, so hreflang must not be present`);
  assert(!/noindex/i.test(html.match(/<meta name="robots"[^>]*>/)?.[0] ?? ""), `${where}: source pages must be indexable`);
  assert(/<html lang="en"/.test(html) && html.includes('name="viewport"'));
  assert.equal((html.match(/<meta name="description"/g) ?? []).length, 1);
  for (const property of ["og:title", "og:description", "og:image", "og:url", "og:image:width", "og:image:height", "og:image:alt"])
    assert(html.includes(`property="${property}"`), `${where}: ${property}`);
  for (const name of ["twitter:card", "twitter:image", "twitter:image:alt"]) assert(html.includes(`name="${name}"`), `${where}: ${name}`);
  // Structured data parses and every @id is unique.
  const ld = [...html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)];
  assert.equal(ld.length, 1, `${where}: one JSON-LD block`);
  const ids = JSON.parse(ld[0][1])["@graph"].map((n) => n["@id"]).filter(Boolean);
  assert.equal(ids.length, new Set(ids).size, `${where}: duplicate @id`);

  // Body: one h1, headings never skip a level, landmarks present.
  const body = html.slice(html.indexOf("<body"));
  assert.equal((body.match(/<h1[ >]/g) ?? []).length, 1, `${where}: exactly one h1`);
  let level = 0;
  for (const [, n] of body.matchAll(/<h([1-6])[ >]/g)) {
    assert(Number(n) <= level + 1, `${where}: heading level jumps from h${level} to h${n}`);
    level = Number(n);
  }
  assert(body.includes("<main") && body.includes("<header") && body.includes("<footer") && body.includes("skip-link"), `${where}: landmarks`);

  // Images: alt text, explicit dimensions that match the file, sensible weight.
  for (const [tag] of body.matchAll(/<img\b[^>]*>/g)) {
    // The Wirl demo fills one hidden, decorative image from script.
    if (/\shidden[\s/>]/.test(tag) && !/\ssrc=/.test(tag)) continue;
    images++;
    const src = tag.match(/\ssrc="([^"]+)"/)?.[1];
    assert(src, `${where}: image without src`);
    assert(/\salt="/.test(tag), `${where}: ${src} has no alt attribute`);
    const w = Number(tag.match(/\swidth="(\d+)"/)?.[1]);
    const h = Number(tag.match(/\sheight="(\d+)"/)?.[1]);
    assert(w > 0 && h > 0, `${where}: ${src} needs width and height`);
    if (/\.(png|webp|jpe?g)$/.test(src)) {
      const bytes = await readFile(join(web, src));
      const size = dimensions(bytes, src);
      assert(size, `${where}: cannot read ${src}`);
      assert(Math.abs(size[0] / size[1] - w / h) < 0.02, `${where}: ${src} is ${size.join("x")} but is declared ${w}x${h}`);
      assert(bytes.length <= (/shots\//.test(src) ? 175_000 : 100_000), `${where}: ${src} is ${bytes.length} bytes`);
    }
  }
  // Links: collect internal links for the orphan check; no empty or placeholder links.
  for (const [, href] of body.matchAll(/<a\b[^>]*\shref="([^"]*)"/g)) {
    assert(href && href !== "#", `${where}: empty link`);
    const clean = href.split("#")[0].split("?")[0];
    if (inbound.has(clean) && clean !== path) inbound.get(clean).add(path);
  }
  for (const [, tag] of body.matchAll(/<a\b([^>]*target="_blank"[^>]*)>/g)) assert(/rel="[^"]*noopener/.test(tag), `${where}: _blank link without noopener`);

  // Task pages: enough original text and no sentence copied between pages.
  if (path !== "/" && guides.some((g) => g.slug === path.slice(1))) {
    const text = plain(body.slice(body.indexOf("<main"), body.indexOf("</main>")));
    const words = text.split(" ").length;
    assert(words >= 150, `${where}: only ${words} words of content`);
    for (const sentence of text.split(/(?<=[.!?])\s+/).filter((s) => s.split(" ").length >= 9)) {
      const key = sentence.toLowerCase();
      const first = sentences.get(key);
      if (first && first !== path) assert.fail(`${where} repeats a sentence from ${first}: "${sentence}"`);
      sentences.set(key, path);
    }
  }
}

// Every task page is linked from the features page and from at least two other pages.
for (const g of guides) {
  const found = inbound.get(`/${g.slug}`);
  assert(found.has("/features"), `/${g.slug} is not linked from /features`);
  assert(found.size >= 3, `/${g.slug} has only ${found.size} internal links in (${[...found]})`);
}

// Articles: linked from the index and one other page, with the author, dates and a preview picture of their own.
const feed = await read("feed.xml");
for (const p of posts) {
  const html = await read(`blog/${p.slug}.html`);
  const nodes = JSON.parse(html.match(/ld\+json">([\s\S]*?)<\/script>/)[1])["@graph"];
  const article = nodes.find((n) => n["@type"] === "BlogPosting");
  assert(article && article.headline === p.heading && article.datePublished === p.published && article.author["@id"].endsWith("#creator"), `${p.slug}: article markup`);
  assert(html.includes('property="og:type" content="article"') && html.includes(`datetime="${p.published}"`), `${p.slug}: dates`);
  assert(inbound.get(`/blog/${p.slug}`).has("/blog") && inbound.get(`/blog/${p.slug}`).size >= 2, `/blog/${p.slug} needs more internal links`);
  assert(feed.includes(`<link>${origin}/blog/${p.slug}</link>`), `${p.slug} is not in the feed`);
}
for (const card of ["blog", "wirl", "studio", ...posts.map((p) => p.slug)]) assert.deepEqual(dimensions(await readFile(join(web, `assets/social/${card}.jpg`)), card), [1200, 630], `assets/social/${card}.jpg; run website/scripts/social-cards.mjs`);

// Crawl rules and discovery files.
const sitemap = await read("sitemap.xml");
const locs = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
assert.deepEqual(locs, pages.map(([, path]) => origin + path), "sitemap.xml must list every page exactly once, in page order");
assert(locs.every((loc) => !/\.html|\?|#/.test(loc)), "sitemap uses clean, parameter-free URLs");
const robots = await read("robots.txt");
assert(/^User-agent: \*\nAllow: \/\nSitemap: /.test(robots) && !/Disallow: \/\s*$/m.test(robots), "robots.txt allows crawling and names the sitemap");
assert(robots.includes(`Sitemap: ${origin}/sitemap.xml`));
const llms = await read("llms.txt");
// Tools that are not released yet are not offered to answer engines.
const unreleased = new Set(await Promise.all(pages.filter(([f]) => f.startsWith("tools/")).map(async ([f, path]) => ((await read(f)).includes('class="tool-soon"') ? path : null))));
for (const [, path] of pages) if (path !== "/privacy" && !unreleased.has(path)) assert(llms.includes(`](${origin}${path === "/about" ? "/about#creator" : path})`), `llms.txt does not link ${path}`);
// The flat vercel.json must keep clean URLs and not redirect crawlers away.
const vercel = JSON.parse(await read("vercel.json"));
assert.equal(vercel.cleanUrls, true);
assert.equal(vercel.trailingSlash, false);
assert(!vercel.redirects, "unexpected redirects would need to be covered by the sitemap");
const og = await stat(join(web, "assets/og-image.jpg"));
assert(og.size < 300_000);
assert.deepEqual(dimensions(await readFile(join(web, "assets/og-image.jpg")), "og-image.jpg"), [1200, 630]);
console.log(`SEO: ${pages.length} pages: titles, descriptions, canonicals, no hreflang, ${images} images with alt text and matching dimensions, heading order, internal links, unique task-page text, sitemap, robots and llms.txt verified.`);
