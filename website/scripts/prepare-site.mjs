// Static discovery assets. Production identity is configured once in site-config.json.
import { readFile, writeFile, cp, mkdir, stat } from "node:fs/promises";
import { resolve } from "node:path";
const source = resolve(import.meta.dirname, "..");
const config = JSON.parse(
  await readFile(resolve(source, "site-config.json"), "utf8"),
);
const origin = new URL(config.origin).origin;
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
    "styles.css",
    "palette.css",
    "theme.js",
    "appearance-reveal.js",
    "app.js",
    "site.js",
    "catalogue.js",
    "downloads.json",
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
  [
    "index.html",
    "/",
    "Filewirl — Offline image and PDF tools",
    "Convert, compress, resize and watermark images, and organise, merge and protect PDFs, on your own computer. Free, open source and offline; originals stay untouched. macOS developer preview available.",
  ],
  [
    "features.html",
    "/features.html",
    "Filewirl features — Offline image and PDF tools",
    "Explore Filewirl's image tools, PDF organising, merging, splitting, compression and protection, task search and SHA-256 verification, with supported formats and what the published preview includes.",
  ],
];
for (const [file, path, title, description] of pages) {
  let html = await readFile(resolve(output, file), "utf8");
  html = html.replace(
    /\s*<!-- discovery:start -->[\s\S]*?<!-- discovery:end -->/,
    "",
  );
  html = html
    .replace(/<title>[^<]*<\/title>/, `<title>${title}</title>`)
    .replace(
      /(<meta\s+name="description"\s+content=")[^"]*("\s*\/>)/,
      `$1${description}$2`,
    );
  html = html
    .replace(
      /(<meta\s+property="og:title"\s+content=")[^"]*("\s*\/>)/,
      `$1${title}$2`,
    )
    .replace(
      /(<meta\s+property="og:description"\s+content=")[^"]*("\s*\/>)/,
      `$1${description}$2`,
    );
  html = html.replace(
    /https:\/\/raw.githubusercontent.com\/RohitPulamarasetty\/filewirl\/main\/website\/assets\/social-preview.png/g,
    `${origin}/assets/social-preview.png`,
  );
  const graph = [
    {
      "@type": "WebSite",
      "@id": `${origin}/#website`,
      url: origin + "/",
      name: "Filewirl",
    },
    {
      "@type": "SoftwareApplication",
      "@id": `${origin}/#software`,
      name: "Filewirl",
      url: origin + "/",
      applicationCategory: "MultimediaApplication",
      operatingSystem: "macOS 13 or later (developer preview)",
      description,
      license: "https://www.apache.org/licenses/LICENSE-2.0",
      isAccessibleForFree: true,
      offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
      author: {
        "@type": "Person",
        name: "Rohit Kumar Pulamarasetty",
        url: "https://linktr.ee/rohitpulamarasetty",
        sameAs: ["https://github.com/RohitPulamarasetty"],
      },
    },
    ...(path === "/"
      ? []
      : [
          {
            "@type": "BreadcrumbList",
            itemListElement: [
              {
                "@type": "ListItem",
                position: 1,
                name: "Filewirl",
                item: origin + "/",
              },
              {
                "@type": "ListItem",
                position: 2,
                name: "Features",
                item: origin + path,
              },
            ],
          },
        ]),
  ];
  const block = `\n    <!-- discovery:start -->\n    <link rel="canonical" href="${origin + path}" />\n    <meta name="robots" content="${preview ? "noindex, follow" : "index, follow"}" />\n    <meta property="og:url" content="${origin + path}" />\n    <meta name="twitter:title" content="${title}" />\n    <meta name="twitter:description" content="${description}" />\n    <meta name="twitter:image" content="${origin}/assets/social-preview.png" />\n    <link rel="apple-touch-icon" href="assets/filewirl-192.png" />\n    <script type="application/ld+json">${JSON.stringify({ "@context": "https://schema.org", "@graph": graph })}</script>\n    <!-- discovery:end -->\n`;
  html = html.replace(/[ \t]*<\/head>/, block + "  </head>");
  await writeFile(resolve(output, file), html);
}
await writeFile(
  resolve(output, "sitemap.xml"),
  `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${pages.map(([, path]) => `<url><loc>${origin + path}</loc></url>`).join("")}</urlset>\n`,
);
await writeFile(
  resolve(output, "robots.txt"),
  `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`,
);
console.log(
  `Prepared ${preview ? "non-indexable preview" : "production"} website for ${origin}`,
);
