// Proves that moving the website to another domain is a build setting only.
//
// The site is built three ways (default, SITE_URL=https://filewirl.app with the
// optional Search Console and GA4 settings, and a preview) into temporary
// directories, and every generated address, sitemap entry, robots rule and
// llms.txt link is checked. Nothing here touches the network or the source tree.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, readdir, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { readPosts } from "../website/scripts/blog.mjs";
import { slug as toolSlug } from "../website/scripts/tool-pages.mjs";

const root = resolve(import.meta.dirname, "..");
const web = join(root, "website");
const config = JSON.parse(await readFile(join(web, "site-config.json"), "utf8"));
const defaultOrigin = new URL(config.origin).origin;
// The configured production origin must be filewirl.app; SITE_URL is exercised
// with a different https host to prove the setting, not the file, decides.
assert.equal(defaultOrigin, "https://filewirl.app", "site-config.json must name the production domain");
const newOrigin = "https://staging.example.org";
const { pages: content } = JSON.parse(await readFile(join(web, "pages.json"), "utf8"));
const { guides } = JSON.parse(await readFile(join(web, "guides.json"), "utf8"));
const features = JSON.parse(await readFile(join(web, "features.json"), "utf8"));
const pages = [
  ["index.html", "/"],
  ["features.html", "/features"],
  ["download.html", "/download"],
  ["about.html", "/about"],
  ["privacy.html", "/privacy"],
  ...guides.map((g) => [`${g.slug}.html`, `/${g.slug}`]),
  ...content.map((g) => [`${g.slug}.html`, `/${g.slug}`]),
  ...features.categories.flatMap((c) => c.tools).map((t) => [`tools/${toolSlug(t.name)}.html`, `/tools/${toolSlug(t.name)}`]),
  ["blog.html", "/blog"],
  ...(await readPosts(web)).map((p) => [`blog/${p.slug}.html`, `/blog/${p.slug}`]),
];
// Articles and three pages have a preview picture of their own.
const card = (path) => (path.startsWith("/blog/") ? `social/${path.slice(6)}` : ["/blog", "/wirl", "/studio"].includes(path) ? `social${path}` : "og-image");
const upcoming = new Set(features.categories.flatMap((c) => c.tools).filter((t) => t.status === "upcoming").map((t) => `/tools/${toolSlug(t.name)}`));
const token = "abcdefghijklmnopqrstuvwxyz0123456789";
const analytics = "G-ABCDEF1234";
const temp = await mkdtemp(join(tmpdir(), "filewirl-domain-"));

function build(name, env, { expectFailure = false } = {}) {
  const output = join(temp, name);
  const clean = { ...process.env };
  for (const key of ["SITE_URL", "GOOGLE_SITE_VERIFICATION", "GA_MEASUREMENT_ID", "VERCEL_ENV"]) delete clean[key];
  const run = () =>
    execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), output], {
      env: { ...clean, ...env },
      stdio: "pipe",
    });
  if (expectFailure) {
    assert.throws(run, `${name} should have been refused`);
    return output;
  }
  run();
  return output;
}
const text = (output, file) => readFile(join(output, file), "utf8");
const head = (html) => html.match(/<!-- discovery:start -->[\s\S]*<!-- discovery:end -->/)[0];
const ldJson = (html) => JSON.parse(html.match(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/)[1]);
const urlsIn = (value, found = []) => {
  if (typeof value === "string") {
    if (/^https?:\/\//.test(value)) found.push(value);
  } else if (Array.isArray(value)) value.forEach((v) => urlsIn(v, found));
  else if (value && typeof value === "object") Object.values(value).forEach((v) => urlsIn(v, found));
  return found;
};
// The only addresses that are allowed to be on a different site: the project's
// own GitHub pages, licences, the creator's profiles and image credits.
const external = /^https:\/\/(schema\.org$|(github\.com|www\.apache\.org|www\.linkedin\.com|www\.instagram\.com|x\.com|linktr\.ee|commons\.wikimedia\.org|www\.googletagmanager\.com)\/)/;

async function verify(output, origin, { production, otherOrigin }) {
  for (const [file, path] of pages) {
    const html = await text(output, file);
    const block = head(html);
    const url = origin + path;
    assert(block.includes(`<link rel="canonical" href="${url}" />`), `${file}: canonical`);
    assert(block.includes(`property="og:url" content="${url}"`), `${file}: og:url`);
    assert(block.includes(`property="og:image" content="${origin}/assets/${card(path)}.jpg"`), `${file}: og:image`);
    assert(block.includes(`name="twitter:image" content="${origin}/assets/${card(path)}.jpg"`), `${file}: twitter:image`);
    assert(block.includes(`<link rel="author" href="${origin}/about#creator" />`), `${file}: author link`);
    assert(block.includes('property="og:image:width" content="1200"') && block.includes('property="og:image:height" content="630"'));
    assert(!block.includes(otherOrigin), `${file}: discovery block still names ${otherOrigin}`);
    // Every address in structured data is either on this origin or a known external site.
    const graph = ldJson(html);
    for (const address of urlsIn(graph)) {
      assert(address.startsWith(origin + "/") || external.test(address), `${file}: unexpected address ${address}`);
    }
    const ids = graph["@graph"].map((node) => node["@id"]).filter(Boolean);
    assert(ids.every((id) => id.startsWith(origin + "/")), `${file}: an @id is not on ${origin}`);
    assert(graph["@graph"].some((n) => n["@id"] === `${url}#webpage` && n.url === url), `${file}: WebPage url`);
    // Navigation stays relative or root-relative, so it follows whichever domain serves it.
    for (const [, value] of html.replace(block, "").matchAll(/\b(?:href|src)="(https?:\/\/[^"]+)"/g)) {
      assert(!value.startsWith(otherOrigin) && !value.startsWith(origin), `${file}: absolute self link ${value}`);
    }
    const robots = block.match(/<meta name="robots" content="([^"]+)"/)[1];
    assert.equal(robots, production ? "index, follow, max-image-preview:large" : "noindex, follow", `${file}: robots meta`);
  }
  const sitemap = await text(output, "sitemap.xml");
  const locs = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
  assert.deepEqual(
    locs,
    pages.map(([, path]) => origin + path),
    "sitemap lists every page once, in order, on the configured origin",
  );
  assert(!sitemap.includes(".html") && !sitemap.includes(otherOrigin));
  const robots = await text(output, "robots.txt");
  if (production) {
    assert.equal(robots, `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`);
  } else {
    assert.equal(robots, "User-agent: *\nDisallow: /\n");
  }
  const llms = await text(output, "llms.txt");
  assert(!llms.includes(otherOrigin), `llms.txt still names ${otherOrigin}`);
  for (const [, path] of pages.filter(([, p]) => p !== "/" && p !== "/about" && p !== "/privacy")) {
    // Tools no published release has yet must not be offered to assistants.
    const listed = llms.includes(`](${origin}${path})`);
    assert.equal(listed, !upcoming.has(path), `llms.txt ${listed ? "offers the unreleased" : "is missing"} ${path}`);
  }
  assert(llms.includes(`](${origin}/)`) && llms.includes(`](${origin}/about#creator)`));
  for (const [, address] of llms.matchAll(/\]\((https?:\/\/[^)]+)\)/g)) {
    assert(address.startsWith(origin + "/") || address.startsWith("https://github.com/RohitPulamarasetty/filewirl"), `llms.txt: unexpected link ${address}`);
  }
}

try {
  // 1. The default build names the production domain.
  const standard = build("default", {});
  await verify(standard, defaultOrigin, { production: true, otherOrigin: newOrigin });
  for (const [file] of pages) {
    const html = await text(standard, file);
    assert(!html.includes("google-site-verification") && !html.includes("ga-measurement-id") && !html.includes("analytics.js"), `${file}: optional settings leaked into the default build`);
  }

  // 2. Another domain, with Search Console and GA4 settings, from environment variables only.
  const moved = build("alternate-domain", { SITE_URL: `${newOrigin}/`, GOOGLE_SITE_VERIFICATION: token, GA_MEASUREMENT_ID: analytics });
  await verify(moved, newOrigin, { production: true, otherOrigin: defaultOrigin });
  for (const [file] of pages) {
    const html = await text(moved, file);
    assert(html.includes(`<meta name="google-site-verification" content="${token}" />`), `${file}: Search Console tag`);
    assert(html.includes(`<meta name="ga-measurement-id" content="${analytics}" />`) && html.includes('<script src="/analytics.js" defer></script>'), `${file}: analytics`);
  }
  assert((await stat(join(moved, "analytics.js"))).isFile());
  // A path or query on SITE_URL is ignored: only the origin is used.
  const trimmed = build("with-path", { SITE_URL: `${newOrigin}/some/path?x=1` });
  assert((await text(trimmed, "index.html")).includes(`<link rel="canonical" href="${newOrigin}/" />`));
  // What stays on the production domain is limited to the install commands
  // (they carry a pinned script digest), never a page or its metadata.
  const leftovers = [];
  const walk = async (dir) => {
    for (const entry of await readdir(join(moved, dir), { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) await walk(path);
      else if (/\.(html|json|txt|xml|js|css|sh)$/.test(entry.name) && (await text(moved, path)).includes(defaultOrigin)) leftovers.push(path);
    }
  };
  await walk("");
  assert.deepEqual(leftovers.sort(), ["downloads.json", "install.sh"], `unexpected files still name ${defaultOrigin}: ${leftovers}`);

  // 3. Previews never ask to be indexed, whatever domain they use, and never carry the optional tags.
  const preview = build("preview", { SITE_URL: newOrigin, VERCEL_ENV: "preview", GOOGLE_SITE_VERIFICATION: token, GA_MEASUREMENT_ID: analytics });
  await verify(preview, newOrigin, { production: false, otherOrigin: defaultOrigin });
  for (const [file] of pages) {
    const html = await text(preview, file);
    assert(!html.includes("google-site-verification") && !html.includes("ga-measurement-id"), `${file}: preview carries production-only tags`);
  }

  // 4. Mistakes fail the build instead of publishing wrong addresses.
  build("insecure", { SITE_URL: "http://example.com" }, { expectFailure: true });
  build("bad-analytics", { GA_MEASUREMENT_ID: "UA-123" }, { expectFailure: true });
  build("bad-token", { GOOGLE_SITE_VERIFICATION: "<script>" }, { expectFailure: true });
  console.log(
    `Domain: ${pages.length} pages build for ${defaultOrigin} and ${newOrigin} from environment settings alone; canonical, Open Graph, structured data, sitemap, robots, llms.txt, Search Console and GA4 tags verified; previews stay noindex; invalid settings are refused.`,
  );
} finally {
  await rm(temp, { recursive: true, force: true });
}
