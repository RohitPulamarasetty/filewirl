// Static discovery assets. Production identity is configured once in
// site-config.json; each page's own <title> and meta description are the
// source for its search and social metadata, and downloads.json supplies the
// version, operating systems and download links, so nothing is typed twice.
//
//   node scripts/prepare-site.mjs            # refresh the source pages in place
//   node scripts/prepare-site.mjs .output    # build a fresh output directory
import { writeToolPages } from "./tool-pages.mjs";
import { readFile, writeFile, cp, mkdir, stat } from "node:fs/promises";
import { resolve } from "node:path";
import { writeGuides } from "./guides.mjs";
import { writeContentPages } from "./content.mjs";
import { writeBlog } from "./blog.mjs";
const source = resolve(import.meta.dirname, "..");
const read = async (name) => JSON.parse(await readFile(resolve(source, name), "utf8"));
const config = await read("site-config.json");
const downloads = await read("downloads.json");
// SITE_URL overrides the origin in site-config.json without a code change, so
// the production domain can be switched in the hosting dashboard and redeployed.
const siteUrl = new URL(process.env.SITE_URL || config.origin);
if (siteUrl.protocol !== "https:" && siteUrl.hostname !== "localhost") {
  throw Error(`SITE_URL must be an https address, not ${siteUrl.origin}`);
}
const origin = siteUrl.origin;
// Optional Search Console HTML-tag verification token (the content value only).
// Optional GA4 measurement ID. Production only; the page script asks first where the browser asks not to be tracked.
const gaId = process.env.GA_MEASUREMENT_ID || "";
if (gaId && !/^G-[A-Z0-9]{6,12}$/.test(gaId)) throw Error("GA_MEASUREMENT_ID must look like G-XXXXXXXXXX.");
const verification = process.env.GOOGLE_SITE_VERIFICATION || "";
if (verification && !/^[A-Za-z0-9_-]{20,100}$/.test(verification)) {
  throw Error("GOOGLE_SITE_VERIFICATION must be the token from the Search Console meta tag, nothing else.");
}
const repository = config.repository;
const output = process.argv[2] ? resolve(process.argv[2]) : source;
const preview = process.env.VERCEL_ENV === "preview";
if (output !== source) {
  try {
    await stat(output);
    throw Error("Choose a fresh output directory.");
  } catch (e) {
    if (e.code !== "ENOENT") throw e;
  }
  await mkdir(output, { recursive: true });
  for (const item of [
    "index.html",
    "features.html",
    "download.html",
    "about.html",
    "privacy.html",
    "404.html",
    "analytics.js",
    "styles.css",
    "theme.js",
    "appearance-reveal.js",
    "app.js",
    "site.js",
    "catalogue.js",
    "search.js",
    "blog.js",
    "download.js",
    "downloads.json",
    "github-stats.json",
    "features.json",
    "assets",
    "samples",
    "llms.txt",
    "install.sh",
    "favicon.ico",
    "apple-touch-icon.png",
    "site.webmanifest",
  ])
    await cp(resolve(source, item), resolve(output, item), {
      recursive: true,
      errorOnExist: true,
      force: false,
    });
}

// styles.css pulls in palette.css (shared with Studio) and demo.css with @import.
// A browser only discovers an import after it has downloaded and parsed the
// stylesheet, which adds a round trip before anything can be drawn. The built
// site therefore carries one flat stylesheet; the sources keep the imports.
if (output !== source) {
  const sheet = resolve(output, "styles.css");
  let css = await readFile(sheet, "utf8");
  for (const name of ["palette.css", "demo.css"]) {
    const statement = `@import url("${name}");`;
    if (!css.includes(statement)) throw Error(`styles.css no longer imports ${name}`);
    css = css.replace(statement, `/* ${name} */\n${(await readFile(resolve(source, name), "utf8")).trim()}\n`);
  }
  if (/@import/.test(css)) throw Error("styles.css has an @import that the build does not inline.");
  await writeFile(sheet, css);
}

const guides = await writeGuides(source, output, origin);
const content = await writeContentPages(source, output, origin);
const tools = await writeToolPages(source, output, origin);
const posts = await writeBlog(source, output, origin);
const pages = [
  ["index.html", "/", "WebPage", null],
  ["features.html", "/features", "CollectionPage", "Features"],
  ["download.html", "/download", "WebPage", "Download"],
  ["about.html", "/about", "AboutPage", "About"],
  ["privacy.html", "/privacy", "WebPage", "Privacy"],
  ...guides.map((g) => [`${g.slug}.html`, `/${g.slug}`, "WebPage", g.link, ["Guides", "/features#guides"], g]),
  ...content.map((p) => [`${p.slug}.html`, `/${p.slug}`, p.type, p.link, p.parent]),
  ...tools.map((t) => [t.file, t.path, "WebPage", t.link, t.parent, t.details]),
  ["blog.html", "/blog", "CollectionPage", "Blog"],
  ...posts.map((p) => [`blog/${p.slug}.html`, `/blog/${p.slug}`, "WebPage", p.heading, ["Blog", "/blog"]]),
];
const GROUPS = { "/": "home", "/features": "tool", "/download": "download", "/about": "about", "/privacy": "privacy", "/compare": "compare", "/docs": "docs", "/faq": "docs", "/changelog": "release", "/blog": "blog", "/wirl": "product", "/studio": "product", "/support": "docs" };
const social = `${origin}/assets/og-image.jpg`;
const socialAlt =
  "Filewirl: all your file tools, on your computer. Free and open source, for macOS, Windows and Linux.";
// Pages with a card of their own; scripts/social-cards.mjs draws them.
const cardFor = (path) => (path.startsWith("/blog/") ? path.slice(6) : ["/blog", "/wirl", "/studio"].includes(path) ? path.slice(1) : null);
const creator = {
  name: "Rohit Kumar Pulamarasetty",
  sameAs: [
    "https://github.com/RohitPulamarasetty",
    "https://www.linkedin.com/in/rohit-kumar-pulamarasetty/",
    "https://www.instagram.com/rohitpulamarasetty",
    "https://x.com/RPulamarasetty",
    "https://linktr.ee/rohitpulamarasetty",
  ],
};
// Only verified installers count. The operating systems and version published
// in structured data follow the release metadata automatically.
const available = downloads.platforms
  .map((platform) => ({
    platform,
    artifacts: platform.artifacts.filter((a) => a.verified === true),
  }))
  .filter(({ artifacts }) => artifacts.length);
const newest = available[0]?.artifacts[0];
const attr = (value) =>
  value.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
const plain = (t) =>
  t
    .replace(/<[^>]+>/g, "")
    .replace(/&amp;/g, "&")
    .replace(/&quot;/g, '"')
    .replace(/\s+/g, " ")
    .trim();

for (const [file, path, pageType, crumb, parent, guide] of pages) {
  let html = await readFile(resolve(output, file), "utf8");
  html = html.replace(/\s*<!-- discovery:start -->[\s\S]*?<!-- discovery:end -->/, "");
  // Discover the same absolute font URL before the synchronous theme script.
  // The early preload works on a cold navigation as well as a warm cache;
  // font-display: swap keeps content readable if the font is unavailable.
  const fontPreload = '<link rel="preload" href="/assets/fonts/mona-sans.woff2" as="font" type="font/woff2" crossorigin fetchpriority="high" />';
  html = html.replace(/^ *<link rel="preload" href="\/assets\/fonts\/mona-sans\.woff2"[^>]*>\s*\n/gm, "");
  html = html.replace(/(    <script src="\/?theme\.js"[^>]*>)/, '    ' + fontPreload + '\n$1');
  const title = plain(html.match(/<title>([^<]*)<\/title>/)[1]);
  const description = plain(
    html.match(/<meta\s+name="description"\s+content="([^"]*)"/)[1],
  );
  const url = origin + path;
  const post = posts.find((p) => path === `/blog/${p.slug}`);
  const card = cardFor(path);
  const picture = card ? `${origin}/assets/social/${card}.jpg` : social;
  const pictureAlt = card ? `${post?.heading ?? title}. Filewirl.` : socialAlt;
  // The questions page: the markup is read from the visible questions, so the two always agree.
  const asked = path === "/faq" ? [...html.matchAll(/<details><summary>([\s\S]*?)<\/summary>([\s\S]*?)<\/details>/g)].map(([, q, a]) => [plain(q), plain(a.replace(/<\/(p|li)>/g, " "))]) : [];
  const person = { "@type": "Person", "@id": `${origin}/about#creator`, name: creator.name, url: `${origin}/about#creator`, sameAs: creator.sameAs, ...(path === "/about" ? { mainEntityOfPage: { "@id": `${url}#webpage` } } : {}) };
  const graph = [
    {
      "@type": "WebSite",
      "@id": `${origin}/#website`,
      url: origin + "/",
      name: "Filewirl",
      alternateName: config.alternateNames,
      description: config.tagline,
      inLanguage: "en",
      publisher: { "@id": `${origin}/#organization` },
    },
    {
      "@type": "Organization",
      "@id": `${origin}/#organization`,
      name: "Filewirl",
      url: origin + "/",
      logo: { "@type": "ImageObject", url: `${origin}/assets/filewirl-512.png`, width: 512, height: 512 },
      founder: { "@id": person["@id"] },
      sameAs: [repository],
    },
    {
      "@type": "SoftwareApplication",
      "@id": `${origin}/#software`,
      name: "Filewirl",
      url: origin + "/",
      alternateName: config.alternateNames,
      slogan: config.tagline,
      description: config.description,
      applicationCategory: "UtilitiesApplication",
      applicationSubCategory: config.category,
      operatingSystem: available.length
        ? available.map(({ platform }) => platform.name).join(", ")
        : "macOS",
      ...(available.length
        ? { softwareRequirements: available.map(({ platform }) => platform.requirements).filter(Boolean).join(" ") }
        : {}),
      ...(newest ? { softwareVersion: newest.version, downloadUrl: newest.url } : {}),
      installUrl: `${origin}/download`,
      releaseNotes: `${repository}/releases`,
      license: "https://www.apache.org/licenses/LICENSE-2.0",
      isAccessibleForFree: true,
      offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
      featureList: [
        "Convert, compress, resize and edit images",
        "Merge, split, protect and organise PDFs",
        "Convert documents, slides, spreadsheets and data files",
        "Create and extract ZIP, 7Z and TAR archives",
        "Convert, trim and join audio and video",
        "Rename, compare and check files, and find duplicates",
        "Wirl: quick actions for selected files, without opening the full app",
        "Studio: previews, settings and batches",
        "Works offline; files are never uploaded",
        "Originals are never changed",
      ],
      screenshot: `${origin}/assets/shots/studio-home-light-1600.webp`,
      image: social,
      creator: { "@id": person["@id"] },
      author: { "@id": person["@id"] },
      sameAs: [repository],
    },
    {
      "@type": "SoftwareSourceCode",
      "@id": `${origin}/#source`,
      name: "Filewirl source code",
      codeRepository: repository,
      license: "https://www.apache.org/licenses/LICENSE-2.0",
      author: { "@id": person["@id"] },
    },
    person,
    {
      "@type": pageType,
      "@id": `${url}#webpage`,
      url,
      name: title,
      description,
      inLanguage: "en",
      isPartOf: { "@id": `${origin}/#website` },
      primaryImageOfPage: { "@type": "ImageObject", url: picture, width: 1200, height: 630 },
      ...(crumb ? { breadcrumb: { "@id": `${url}#breadcrumb` } } : {}),
      ...(path === "/" ? { about: { "@id": `${origin}/#software` } } : {}),
    },
    // Task pages: HowTo and FAQPage are generated from the same data as the
    // visible steps and questions, so the markup never says more than the page.
    ...(guide
      ? [
          {
            "@type": "HowTo",
            "@id": `${url}#howto`,
            name: guide.heading,
            description: guide.lede,
            inLanguage: "en",
            mainEntityOfPage: { "@id": `${url}#webpage` },
            step: guide.steps.map((text, i) => ({ "@type": "HowToStep", position: i + 1, text })),
          },
          {
            "@type": "FAQPage",
            "@id": `${url}#faq`,
            inLanguage: "en",
            mainEntityOfPage: { "@id": `${url}#webpage` },
            mainEntity: guide.questions.map(([name, text]) => ({
              "@type": "Question",
              name,
              acceptedAnswer: { "@type": "Answer", text },
            })),
          },
        ]
      : []),
    ...(post
      ? [
          {
            "@type": "BlogPosting",
            "@id": `${url}#article`,
            headline: post.heading,
            description,
            image: picture,
            datePublished: post.published,
            dateModified: post.updated,
            author: { "@id": person["@id"] },
            publisher: { "@id": `${origin}/#organization` },
            mainEntityOfPage: { "@id": `${url}#webpage` },
            articleSection: post.category,
            keywords: post.tags.join(", "),
            wordCount: post.words,
            inLanguage: "en",
          },
        ]
      : []),
    ...(path === "/blog"
      ? [
          {
            "@type": "Blog",
            "@id": `${url}#blog`,
            url,
            name: "Filewirl Blog",
            inLanguage: "en",
            publisher: { "@id": `${origin}/#organization` },
            blogPost: posts.map((p) => ({ "@type": "BlogPosting", headline: p.heading, url: `${origin}/blog/${p.slug}`, datePublished: p.published, dateModified: p.updated, author: { "@id": person["@id"] } })),
          },
        ]
      : []),
    ...(asked.length
      ? [
          {
            "@type": "FAQPage",
            "@id": `${url}#faq`,
            inLanguage: "en",
            mainEntityOfPage: { "@id": `${url}#webpage` },
            mainEntity: asked.map(([name, text]) => ({ "@type": "Question", name, acceptedAnswer: { "@type": "Answer", text } })),
          },
        ]
      : []),
    ...(crumb
      ? [
          {
            "@type": "BreadcrumbList",
            "@id": `${url}#breadcrumb`,
            itemListElement: [
              { "@type": "ListItem", position: 1, name: "Filewirl", item: origin + "/" },
              ...(parent ? [{ "@type": "ListItem", position: 2, name: parent[0], item: origin + parent[1] }] : []),
              { "@type": "ListItem", position: parent ? 3 : 2, name: crumb, item: url },
            ],
          },
        ]
      : []),
  ];
  const meta = (kind, name, value) => `    <meta ${kind}="${name}" content="${attr(String(value))}" />`;
  const block = [
    "",
    "    <!-- discovery:start -->",
    `    <link rel="canonical" href="${url}" />`,
    meta("name", "robots", preview ? "noindex, follow" : "index, follow, max-image-preview:large"),
    meta("name", "author", creator.name),
    ...(verification && !preview ? [meta("name", "google-site-verification", verification)] : []),
    `    <link rel="author" href="${origin}/about#creator" />`,
    '    <link rel="license" href="https://www.apache.org/licenses/LICENSE-2.0" />',
    meta("property", "og:site_name", "Filewirl"),
    meta("property", "og:locale", "en_US"),
    meta("property", "og:type", post ? "article" : "website"),
    ...(post
      ? [
          meta("property", "article:published_time", post.published),
          meta("property", "article:modified_time", post.updated),
          meta("property", "article:author", `${origin}/about#creator`),
          meta("property", "article:section", post.category),
          ...post.tags.map((t) => meta("property", "article:tag", t)),
        ]
      : []),
    meta("property", "og:url", url),
    meta("property", "og:title", title),
    meta("property", "og:description", description),
    meta("property", "og:image", picture),
    meta("property", "og:image:type", "image/jpeg"),
    meta("property", "og:image:width", 1200),
    meta("property", "og:image:height", 630),
    meta("property", "og:image:alt", pictureAlt),
    meta("name", "twitter:card", "summary_large_image"),
    meta("name", "twitter:title", title),
    meta("name", "twitter:description", description),
    meta("name", "twitter:image", picture),
    meta("name", "twitter:image:alt", pictureAlt),
    meta("name", "content-group", guide ? "tool" : post ? "blog" : GROUPS[path] ?? (path.startsWith("/filewirl-vs-") || path === "/offline-file-converters" ? "compare" : "other")),
    ...(gaId && !preview ? [meta("name", "ga-measurement-id", gaId), '    <script src="/analytics.js" defer></script>'] : []),
    '    <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png" />',
    '    <link rel="alternate" type="application/rss+xml" title="Filewirl Blog" href="/feed.xml" />',
    '    <link rel="manifest" href="/site.webmanifest" />',
    `    <script type="application/ld+json">${JSON.stringify({ "@context": "https://schema.org", "@graph": graph })}</script>`,
    "    <!-- discovery:end -->",
    "",
  ].join("\n");
  html = html.replace(/<link rel="icon" href="(?:\/)?assets\/favicon-96\.png" type="image\/png" \/>/g, '<link rel="icon" href="/assets/favicon-96.png" sizes="96x96" type="image/png" />');
  html = html.replace(/<link rel="icon" href="(?:\/)?assets\/filewirl\.ico" sizes="any" \/>/g, '<link rel="icon" href="/favicon.ico" sizes="any" />');
  html = html.replace(/[ \t]*<\/head>/, block + "  </head>");
  await writeFile(resolve(output, file), html);
}
// llms.txt links follow the configured origin too (the source file is written
// against site-config.json's origin).
{
  const llms = resolve(output, "llms.txt");
  const text = await readFile(llms, "utf8");
  await writeFile(llms, text.split(new URL(config.origin).origin).join(origin));
}
// Only materially edited routes get a date; do not manufacture a new date on each build.
const changedRoutes = new Map([
  ...pages.map(([, path]) => [path, "2026-12-31"]).filter(([path]) => !guides.some((g) => path === `/${g.slug}`)),
  ["/privacy", null],
  ...["/filewirl-vs-ilovepdf", "/filewirl-vs-iloveimg", "/filewirl-vs-smallpdf", "/filewirl-vs-cloudconvert", "/filewirl-vs-freeconvert"].map((r) => [r, "2026-12-23"]),
  ["/filewirl-vs-pdf24", "2026-12-25"],
  ["/changelog", "2026-12-30"],
  ...["/sign-pdf", "/fill-pdf-form", "/redact-pdf", "/repair-pdf", "/barcode-generator", "/subtitle-tools", "/scan-to-searchable-pdf", "/pdf-pages-per-sheet"].map((r) => [r, "2026-12-25"]),
  ...posts.map((p) => [`/blog/${p.slug}`, p.updated]),
]);
await writeFile(
  resolve(output, "sitemap.xml"),
  `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${pages.map(([, path]) => `<url><loc>${origin + path}</loc>${changedRoutes.get(path) ? `<lastmod>${changedRoutes.get(path)}</lastmod>` : ""}</url>`).join("\n")}</urlset>\n`,
);
await writeFile(
  resolve(output, "robots.txt"),
  preview
    ? "User-agent: *\nDisallow: /\n"
    : `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`,
);
console.log(
  `Prepared ${preview ? "non-indexable preview" : "production"} website for ${origin}`,
);
