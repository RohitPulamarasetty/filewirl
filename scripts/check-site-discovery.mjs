import { releasedTools } from "../website/scripts/released-tools.mjs";
import assert from "node:assert/strict";
import { readFile, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { execFileSync } from "node:child_process";
const root = resolve(import.meta.dirname, ".."),
  web = join(root, "website");
const config = JSON.parse(
  await readFile(join(web, "site-config.json"), "utf8"),
);
const origin = new URL(config.origin).origin;
const registry = await releasedTools(root);
const catalogue = JSON.parse(
  await readFile(join(web, "features.json"), "utf8"),
);
assert.deepEqual(
  catalogue.studio_tools.map(({ icon_svg, output, ...tool }) => tool),
  registry,
);
const sitemap = await readFile(join(web, "sitemap.xml"), "utf8");
const { guides } = JSON.parse(await readFile(join(web, "guides.json"), "utf8"));
const titles = new Set(), descriptions = new Set();
const featureList = await readFile(join(web, "features.html"), "utf8");
for (const guide of guides) {
  assert(guide.title.length <= 65 && guide.title.length >= 25, `${guide.slug}: title length ${guide.title.length}`);
  assert(guide.description.length <= 160 && guide.description.length >= 100, `${guide.slug}: description length ${guide.description.length}`);
  assert(/^[a-z0-9]+(-[a-z0-9]+)*$/.test(guide.slug), `${guide.slug}: slug`);
  assert(featureList.includes(`href="/${guide.slug}"`), `${guide.slug} is not linked from /features`);
}
for (const [name, path] of [
  ["index.html", "/"],
  ["features.html", "/features"],
  ["download.html", "/download"],
  ["about.html", "/about"],
  ...guides.map((g) => [`${g.slug}.html`, `/${g.slug}`]),
]) {
  const html = await readFile(join(web, name), "utf8");
  assert(html.includes(`rel="canonical" href="${origin + path}"`));
  assert(html.includes('content="index, follow, max-image-preview:large"'));
  assert(html.includes(`property="og:url" content="${origin + path}"`));
  assert(!/\.html/.test(html.match(/<!-- discovery:start -->[\s\S]*<!-- discovery:end -->/)[0]), "Discovery metadata must use clean URLs");
  assert(html.includes('<title>') && html.includes('name="description"'));
  const scripts = [
    ...html.matchAll(
      /<script type="application\/ld\+json">([\s\S]*?)<\/script>/g,
    ),
  ];
  assert.equal(scripts.length, 1);
  const schema = JSON.parse(scripts[0][1]);
  assert.equal(schema["@context"], "https://schema.org");
  assert(schema["@graph"].some((x) => x["@type"] === "SoftwareApplication"));
  assert(sitemap.includes(`<loc>${origin + path}</loc>`));
  assert(!html.includes("raw.githubusercontent.com"));
  assert.equal((html.match(/<h1[ >]/g) ?? []).length, 1);
  const title = html.match(/<title>([^<]*)<\/title>/)[1];
  const description = html.match(/<meta\s+name="description"\s+content="([^"]*)"/)[1];
  assert(!titles.has(title) && !descriptions.has(description), `${name}: title and description must be unique`);
  titles.add(title);
  descriptions.add(description);
  // No invented ratings or reviews. HowTo appears only on task pages and FAQPage
  // there and on the questions page, where the same text is visible in the body.
  assert(!/AggregateRating|"Review"/.test(scripts[0][1]), name);
  const guide = guides.find((g) => `${g.slug}.html` === name);
  const nodes = schema["@graph"];
  assert.equal(nodes.some((x) => x["@type"] === "FAQPage"), Boolean(guide) || name === "faq.html", `${name}: FAQPage only where questions are`);
  assert.equal(nodes.some((x) => x["@type"] === "HowTo"), Boolean(guide), `${name}: HowTo only on task pages`);
  if (guide) {
    const faq = nodes.find((x) => x["@type"] === "FAQPage");
    assert.equal(faq.mainEntity.length, guide.questions.length);
    for (const [question, answer] of guide.questions) {
      assert(html.includes(`<summary>${question.replace(/&/g, "&amp;")}</summary>`), `${name}: question is not visible on the page: ${question}`);
      assert(faq.mainEntity.some((q) => q.name === question && q.acceptedAnswer.text === answer));
    }
    const howto = nodes.find((x) => x["@type"] === "HowTo");
    assert.equal(howto.step.length, guide.steps.length);
    assert(guide.questions.length >= 2 && guide.steps.length >= 3 && guide.facts.length >= 3, `${name}: task pages need substance`);
  }
  // Every page is in the sitemap and, for task pages, in llms.txt.
  if (guide) assert((await readFile(join(web, "llms.txt"), "utf8")).includes(`](${origin}/${guide.slug})`), `${name} is missing from llms.txt`);
}
const features = await readFile(join(web, "features.html"), "utf8");
for (const tool of registry)
  assert(features.includes(`<h3>${tool.title}</h3>`));
const temp = await mkdtemp(join(tmpdir(), "filewirl-discovery-"));
try {
  const output = join(temp, "preview");
  execFileSync(
    process.execPath,
    [join(web, "scripts/prepare-site.mjs"), output],
    { env: { ...process.env, VERCEL_ENV: "preview" } },
  );
  for (const file of ["index.html", "features.html"])
    assert(
      (await readFile(join(output, file), "utf8")).includes(
        'content="noindex, follow"',
      ),
    );
  assert(
    (await readFile(join(output, "robots.txt"), "utf8")).includes("Disallow: /"),
  );
  assert(
    (await readFile(join(web, "robots.txt"), "utf8")).includes(`Sitemap: ${origin}/sitemap.xml`),
  );
  assert(!(await readFile(join(web, "sitemap.xml"), "utf8")).includes(".html"));
  const person = JSON.parse((await readFile(join(web, "about.html"), "utf8")).match(/ld\+json">([\s\S]*?)<\/script>/)[1])["@graph"].find((x) => x["@type"] === "Person");
  assert.equal(person.url, `${origin}/about#creator`);
  const about = await readFile(join(web, "about.html"), "utf8");
  assert(about.includes('id="creator"'));
  for (const file of ["index.html", "features.html", "download.html", "about.html"])
    assert((await readFile(join(web, file), "utf8")).includes('<a href="/about#creator" rel="author">'), `${file} footer must link to the creator section`);
  // Source remains indexable after an isolated preview build.
  assert(
    (await readFile(join(web, "index.html"), "utf8")).includes(
      'content="index, follow, max-image-preview:large"',
    ),
  );
  assert.throws(() =>
    execFileSync(
      process.execPath,
      [join(web, "scripts/prepare-site.mjs"), output],
      { stdio: "ignore" },
    ),
  );
} finally {
  await rm(temp, { recursive: true, force: true });
}
console.log(
  "Discovery: canonical URLs, crawlable HTML, engine registry, JSON-LD, sitemap and isolated noindex preview builds verified.",
);
