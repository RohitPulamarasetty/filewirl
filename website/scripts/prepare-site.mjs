// Static discovery assets. Production identity is configured once in
// site-config.json; each page's own <title> and meta description are the
// source for its search and social metadata, and downloads.json supplies the
// version, operating systems and download links, so nothing is typed twice.
//
//   node scripts/prepare-site.mjs            # refresh the source pages in place
//   node scripts/prepare-site.mjs .output    # build a fresh output directory
import { readFile, writeFile, cp, mkdir, stat } from "node:fs/promises";
import { resolve } from "node:path";
const source = resolve(import.meta.dirname, "..");
const read = async (name) => JSON.parse(await readFile(resolve(source, name), "utf8"));
const config = await read("site-config.json");
const downloads = await read("downloads.json");
const origin = new URL(config.origin).origin;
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
    "palette.css",
    "styles.css",
    "demo.css",
    "theme.js",
    "appearance-reveal.js",
    "app.js",
    "site.js",
    "catalogue.js",
    "download.js",
    "downloads.json",
    "github-stats.json",
    "features.json",
    "assets",
    "samples",
    "llms.txt",
  ])
    await cp(resolve(source, item), resolve(output, item), {
      recursive: true,
      errorOnExist: true,
      force: false,
    });
}

const pages = [
  ["index.html", "/", "WebPage", null],
  ["features.html", "/features", "CollectionPage", "Features"],
  ["download.html", "/download", "WebPage", "Download"],
  ["about.html", "/about", "AboutPage", "About"],
];
const social = `${origin}/assets/social-preview.jpg`;
const socialAlt =
  "Filewirl: all your file tools, 100% offline. Free and open source for macOS, Windows and Linux.";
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

for (const [file, path, pageType, crumb] of pages) {
  let html = await readFile(resolve(output, file), "utf8");
  html = html.replace(/\s*<!-- discovery:start -->[\s\S]*?<!-- discovery:end -->/, "");
  const title = plain(html.match(/<title>([^<]*)<\/title>/)[1]);
  const description = plain(
    html.match(/<meta\s+name="description"\s+content="([^"]*)"/)[1],
  );
  const url = origin + path;
  const faqBlock = html.match(/<div class="faq-list[^"]*" id="faq">([\s\S]*?)<\/div>/);
  const faq = faqBlock
    ? [...faqBlock[1].matchAll(/<details[^>]*><summary>([\s\S]*?)<\/summary><p>([\s\S]*?)<\/p><\/details>/g)].map(
        (m) => [plain(m[1]), plain(m[2])],
      )
    : [];
  const person = { "@type": "Person", "@id": `${origin}/about#creator`, name: creator.name, url: `${origin}/about#creator`, sameAs: creator.sameAs, ...(path === "/about" ? { mainEntityOfPage: { "@id": `${url}#webpage` } } : {}) };
  const graph = [
    {
      "@type": "WebSite",
      "@id": `${origin}/#website`,
      url: origin + "/",
      name: "Filewirl",
      inLanguage: "en",
      publisher: { "@id": person["@id"] },
    },
    {
      "@type": "SoftwareApplication",
      "@id": `${origin}/#software`,
      name: "Filewirl",
      url: origin + "/",
      description:
        "Filewirl is a free, open-source desktop app that converts, compresses and edits images, PDFs, documents, spreadsheets, audio, video and archives offline. Files are processed on your computer and never uploaded.",
      applicationCategory: "UtilitiesApplication",
      applicationSubCategory: "File conversion and file management",
      operatingSystem: available.length
        ? available.map(({ platform }) => platform.name).join(", ")
        : "macOS, Windows, Linux",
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
      primaryImageOfPage: { "@type": "ImageObject", url: social, width: 1200, height: 630 },
      ...(crumb ? { breadcrumb: { "@id": `${url}#breadcrumb` } } : {}),
      ...(path === "/" ? { about: { "@id": `${origin}/#software` } } : {}),
    },
    ...(crumb
      ? [
          {
            "@type": "BreadcrumbList",
            "@id": `${url}#breadcrumb`,
            itemListElement: [
              { "@type": "ListItem", position: 1, name: "Filewirl", item: origin + "/" },
              { "@type": "ListItem", position: 2, name: crumb, item: url },
            ],
          },
        ]
      : []),
    ...(faq.length
      ? [
          {
            "@type": "FAQPage",
            "@id": `${url}#faq`,
            mainEntity: faq.map(([name, text]) => ({
              "@type": "Question",
              name,
              acceptedAnswer: { "@type": "Answer", text },
            })),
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
    `    <link rel="author" href="${origin}/about#creator" />`,
    '    <link rel="license" href="https://www.apache.org/licenses/LICENSE-2.0" />',
    meta("property", "og:site_name", "Filewirl"),
    meta("property", "og:locale", "en_US"),
    meta("property", "og:type", "website"),
    meta("property", "og:url", url),
    meta("property", "og:title", title),
    meta("property", "og:description", description),
    meta("property", "og:image", social),
    meta("property", "og:image:type", "image/jpeg"),
    meta("property", "og:image:width", 1200),
    meta("property", "og:image:height", 630),
    meta("property", "og:image:alt", socialAlt),
    meta("name", "twitter:card", "summary_large_image"),
    meta("name", "twitter:title", title),
    meta("name", "twitter:description", description),
    meta("name", "twitter:image", social),
    meta("name", "twitter:image:alt", socialAlt),
    '    <link rel="apple-touch-icon" href="assets/filewirl-192.png" />',
    `    <script type="application/ld+json">${JSON.stringify({ "@context": "https://schema.org", "@graph": graph })}</script>`,
    "    <!-- discovery:end -->",
    "",
  ].join("\n");
  html = html.replace(/[ \t]*<\/head>/, block + "  </head>");
  await writeFile(resolve(output, file), html);
}
await writeFile(
  resolve(output, "sitemap.xml"),
  `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${pages.map(([, path]) => `<url><loc>${origin + path}</loc></url>`).join("")}</urlset>\n`,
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
