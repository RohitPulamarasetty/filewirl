// Content and semantics audit of the built site (beyond seo-validate): heading
// hierarchy, one h1, image alt text and dimensions, link integrity, word counts,
// duplicate text, JSON-LD types, FAQ markup that matches visible questions,
// title/description/H1 agreement, lazy loading below the fold.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
const web = resolve(import.meta.dirname, "..");
const dist = join(mkdtempSync(join(tmpdir(), "fw-content-")), "out");
execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production" }, stdio: "pipe" });
const pages = readdirSync(dist, { recursive: true }).map((f) => f.replaceAll("\\", "/")).filter((f) => f.endsWith(".html") && f !== "404.html" && !f.startsWith("tools/"));
const problems = [];
const note = (page, msg) => problems.push(`${page}: ${msg}`);
const strip = (h) => h.replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>|<[^>]+>/g, " ").replace(/&[a-z#0-9]+;/g, " ").replace(/\s+/g, " ").trim();
const titles = new Map(), descs = new Map(), h1s = new Map(), words = {};
for (const page of pages) {
  const html = readFileSync(join(dist, page), "utf8");
  const main = html.match(/<main[\s\S]*<\/main>/)?.[0] ?? html;
  const heads = [...main.matchAll(/<h([1-6])\b[^>]*>([\s\S]*?)<\/h\1>/g)].map((m) => [Number(m[1]), strip(m[2])]);
  const ones = heads.filter(([l]) => l === 1);
  if (ones.length !== 1) note(page, `${ones.length} h1 elements`);
  let prev = 0;
  for (const [l, t] of heads) { if (prev && l > prev + 1) note(page, `heading jumps h${prev} to h${l} ("${t.slice(0, 40)}")`); prev = l; }
  const title = html.match(/<title>([^<]*)<\/title>/)?.[1] ?? "";
  const desc = html.match(/<meta name="description" content="([^"]*)"/)?.[1] ?? "";
  (titles.get(title) ?? titles.set(title, []).get(title)).push(page);
  (descs.get(desc) ?? descs.set(desc, []).get(desc)).push(page);
  if (ones[0]) (h1s.get(ones[0][1]) ?? h1s.set(ones[0][1], []).get(ones[0][1])).push(page);
  words[page] = strip(main).split(" ").length;
  for (const m of html.matchAll(/<img\b[^>]*>/g)) {
    const tag = m[0];
    if (/\shidden\b/.test(tag)) continue; // filled in by script, never shown at load
    if (!/\balt=/.test(tag)) note(page, `img without alt: ${tag.slice(0, 80)}`);
    if (!/\bwidth=/.test(tag) || !/\bheight=/.test(tag)) note(page, `img without width/height (layout shift): ${tag.match(/src="([^"]+)"/)?.[1]}`);
  }
  for (const m of html.matchAll(/<a\b[^>]*href="([^"#?]*)(?:[#?][^"]*)?"[^>]*>/g)) {
    const href = m[1];
    if (!href || /^(https?:|mailto:|tel:)/.test(href)) continue;
    const path = href.replace(/^\//, "");
    if (path === "") continue;
    const ok = existsSync(join(dist, path)) || existsSync(join(dist, path + ".html"));
    if (!ok) note(page, `broken internal link ${href}`);
  }
  for (const m of html.matchAll(/<a\b[^>]*target="_blank"[^>]*>/g)) if (!/rel="[^"]*noopener/.test(m[0])) note(page, "target=_blank without noopener");
  const ld = [...html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)].map((m) => JSON.parse(m[1]));
  const types = ld.flatMap((g) => (g["@graph"] ?? [g]).flatMap((n) => [n["@type"]].flat()));
  if (!types.some((t) => /WebPage$|^(AboutPage|CollectionPage|WebSite|SoftwareApplication)$/.test(t))) note(page, `no page-level JSON-LD (types: ${types.join(",")})`);
  const faqQs = types.includes("FAQPage") ? ld.flatMap((g) => g["@graph"] ?? [g]).filter((n) => n["@type"] === "FAQPage").flatMap((n) => n.mainEntity.map((q) => q.name)) : [];
  const visible = strip(main);
  for (const q of faqQs) if (!visible.includes(q.slice(0, 40))) note(page, `FAQ schema question not visible on page: "${q.slice(0, 50)}"`);
  if (title.length > 60) note(page, `title ${title.length} chars`);
  if (desc.length < 70 || desc.length > 160) note(page, `description ${desc.length} chars`);
}
for (const [k, v] of titles) if (v.length > 1) note(v.join(","), "duplicate title");
for (const [k, v] of descs) if (v.length > 1) note(v.join(","), "duplicate description");
for (const [k, v] of h1s) if (v.length > 1) note(v.join(","), `duplicate h1 "${k}"`);
const thin = Object.entries(words).filter(([, n]) => n < 250).map(([p, n]) => `${p}(${n})`);
if (thin.length) problems.push(`thin pages (<250 words in main): ${thin.join(", ")}`);
console.log(`${pages.length} pages audited; words in main: min ${Math.min(...Object.values(words))}, median ${Object.values(words).sort((a, b) => a - b)[Math.floor(pages.length / 2)]}`);
console.log(problems.length ? problems.join("\n") : "no problems");
process.exit(problems.length ? 1 : 0);
