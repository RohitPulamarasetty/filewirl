// Structured-data and metadata validation of a production build, beyond what
// scripts/check-seo.mjs asserts: length limits, JSON-LD @id references that
// resolve, required schema.org properties, Open Graph image size, sitemap and
// robots consistency, llms.txt shape and a noindex 404 page.
//   node scripts/seo-validate.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const web = resolve(import.meta.dirname, "..");
const temp = await mkdtemp(join(tmpdir(), "filewirl-seo-"));
const dist = join(temp, "site");
execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "", SITE_URL: "" }, stdio: "pipe" });
const origin = JSON.parse(await readFile(join(web, "site-config.json"), "utf8")).origin;
const problems = [];
const bad = (page, msg) => problems.push(`${page}: ${msg}`);
const pages = (await readdir(dist, { recursive: true })).filter((f) => f.endsWith(".html") && f !== "404.html").map((f) => f.replaceAll("\\", "/"));
const titles = new Map(), descriptions = new Map();
let graphs = 0;
for (const file of pages) {
  const html = await readFile(join(dist, file), "utf8");
  const path = file === "index.html" ? "/" : "/" + file.slice(0, -5);
  const one = (re) => html.match(re)?.[1];
  const fontPreload = '<link rel="preload" href="/assets/fonts/mona-sans.woff2" as="font"';
  if (html.split(fontPreload).length !== 2 || html.indexOf(fontPreload) > html.indexOf('rel="stylesheet"') || html.indexOf(fontPreload) > html.search(/<script src="\/?theme\.js"/)) bad(file, "Original font must be preloaded exactly once, before CSS");
  if (!html.includes('<link rel="icon" href="/favicon.ico" sizes="any" />') || !html.includes('<link rel="icon" href="/assets/favicon-96.png" sizes="96x96" type="image/png" />')) bad(file, "Stable square favicon references missing");
  const title = one(/<title>([^<]*)<\/title>/);
  const description = one(/<meta name="description" content="([^"]*)"/);
  if (!title || title.length > 70) bad(file, `title length ${title?.length}`);
  if (!description || description.length < 70 || description.length > 170) bad(file, `description length ${description?.length}`);
  if (titles.has(title)) bad(file, `title duplicates ${titles.get(title)}`);
  if (descriptions.has(description)) bad(file, `description duplicates ${descriptions.get(description)}`);
  titles.set(title, file);
  descriptions.set(description, file);
  if (one(/<link rel="canonical" href="([^"]*)"/) !== origin + (path === "/" ? "/" : path)) bad(file, "canonical does not match path");
  for (const tag of ["og:title", "og:description", "og:url", "og:image", "og:image:alt", "og:type", "og:site_name"]) if (!html.includes(`property="${tag}"`)) bad(file, `missing ${tag}`);
  for (const tag of ["twitter:card", "twitter:title", "twitter:description", "twitter:image", "twitter:image:alt"]) if (!html.includes(`name="${tag}"`)) bad(file, `missing ${tag}`);
  if (/name="robots" content="[^"]*noindex/.test(html)) bad(file, "noindex on a production page");
  if (!/<meta name="viewport"/.test(html) || !/<html lang="en"/.test(html)) bad(file, "viewport or lang missing");
  const blocks = [...html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)];
  if (blocks.length !== 1) bad(file, `${blocks.length} JSON-LD blocks`);
  for (const [, raw] of blocks) {
    let data;
    try {
      data = JSON.parse(raw);
    } catch (e) {
      bad(file, `JSON-LD does not parse: ${e.message}`);
      continue;
    }
    graphs++;
    if (data["@context"] !== "https://schema.org") bad(file, "@context");
    const nodes = data["@graph"];
    const idsDefined = new Set(nodes.map((n) => n["@id"]).filter(Boolean));
    const refs = [];
    const walk = (v) => {
      if (Array.isArray(v)) v.forEach(walk);
      else if (v && typeof v === "object") {
        if (Object.keys(v).length === 1 && v["@id"]) refs.push(v["@id"]);
        Object.values(v).forEach(walk);
      }
    };
    nodes.forEach(walk);
    for (const r of refs) if (!idsDefined.has(r)) bad(file, `JSON-LD reference ${r} is not defined`);
    const byType = (t) => nodes.filter((n) => n["@type"] === t);
    const app = byType("SoftwareApplication")[0];
    for (const k of ["name", "applicationCategory", "operatingSystem", "offers", "description"]) if (!app?.[k]) bad(file, `SoftwareApplication.${k}`);
    if (app && !/^\d+(\.\d+)+$/.test(app.softwareVersion || "")) bad(file, "softwareVersion");
    for (const n of nodes) {
      if (n["@type"] === "FAQPage") for (const q of n.mainEntity) if (!q.name || !q.acceptedAnswer?.text) bad(file, "FAQ question without answer");
      if (n["@type"] === "HowTo" && !(n.step?.length >= 1)) bad(file, "HowTo without steps");
      if (n["@type"] === "BreadcrumbList") n.itemListElement.forEach((it, i) => it.position !== i + 1 && bad(file, "breadcrumb positions"));
      for (const k of ["url", "item", "downloadUrl", "image", "screenshot"]) if (typeof n[k] === "string" && !/^https:\/\//.test(n[k])) bad(file, `${k} is not an absolute https URL`);
    }
    // FAQ/HowTo markup must be backed by visible text on the page.
    const visible = html.replace(/<script[\s\S]*?<\/script>/g, "").replace(/<[^>]+>/g, " ").replace(/&amp;/g, "&").replace(/&quot;/g, '"').replace(/&#39;|&rsquo;/g, "'").replace(/\s+/g, " ");
    for (const n of nodes.filter((n) => n["@type"] === "FAQPage")) for (const q of n.mainEntity) if (!visible.includes(q.name.replace(/\s+/g, " ").replace(/’/g, "'")) && !visible.includes(q.name)) bad(file, `FAQ "${q.name}" is not visible on the page`);
  }
}
// Sitemap, robots, llms.txt
const sitemap = await readFile(join(dist, "sitemap.xml"), "utf8");
const locs = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
if (new Set(locs).size !== locs.length) bad("sitemap.xml", "duplicate URLs");
if (locs.length !== pages.length) bad("sitemap.xml", `${locs.length} URLs for ${pages.length} pages`);
for (const l of locs) if (!l.startsWith(origin + "/") || /\.html|#|\?/.test(l)) bad("sitemap.xml", `bad URL ${l}`);
if (locs.some((l) => l.includes("404"))) bad("sitemap.xml", "lists the 404 page");
if (!/^<\?xml/.test(sitemap) || !sitemap.includes('xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"')) bad("sitemap.xml", "not a sitemap document");
const robots = await readFile(join(dist, "robots.txt"), "utf8");
if (!/^User-agent: \*\nAllow: \/\nSitemap: https:\/\/[^\n]+\/sitemap\.xml\n$/.test(robots)) bad("robots.txt", "unexpected content");
const llms = await readFile(join(dist, "llms.txt"), "utf8");
if (!/^# Filewirl/.test(llms)) bad("llms.txt", "must start with an H1");
if (!/^> /m.test(llms)) bad("llms.txt", "missing summary blockquote");
for (const m of llms.matchAll(/\]\((https?:[^)]+)\)/g)) if (m[1].startsWith(origin) && !locs.includes(m[1].replace(/#.*/, "")) && !/\.(txt|json|sh)$/.test(m[1])) bad("llms.txt", `links to a page not in the sitemap: ${m[1]}`);
// 404 page
const nf = await readFile(join(dist, "404.html"), "utf8");
if (!/name="robots" content="noindex"/.test(nf) || /rel="canonical"/.test(nf)) bad("404.html", "must be noindex without canonical");
// OG image size
const og = await readFile(join(dist, "assets/og-image.jpg"));
let i = 2, w, h;
while (i < og.length) {
  if (og[i] !== 0xff) { i++; continue; }
  const marker = og[i + 1];
  if (marker >= 0xc0 && marker <= 0xc3) { h = og.readUInt16BE(i + 5); w = og.readUInt16BE(i + 7); break; }
  i += 2 + og.readUInt16BE(i + 2);
}
if (w !== 1200 || h !== 630) bad("og-image.jpg", `is ${w}x${h}, pages declare 1200x630`);
await rm(temp, { recursive: true, force: true });
if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`SEO validation: ${pages.length} pages, ${graphs} JSON-LD graphs (all @id references resolve), titles and descriptions unique and within limits, sitemap/robots/llms.txt consistent, 404 is noindex, OG image 1200x630.`);
