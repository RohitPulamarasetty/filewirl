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
    "download.html",
    "about.html",
    "styles.css",
    "demo.css",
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
    "Filewirl — Offline file converter and toolkit for Mac",
    "Convert and edit images, PDFs, documents, spreadsheets, archives, audio and video on your own computer. Free, open source and offline; files are never uploaded and originals stay untouched. macOS developer preview available.",
  ],
  [
    "download.html",
    "/download.html",
    "Download Filewirl — Free offline file toolkit for Mac",
    "Download the Filewirl macOS developer preview, check its SHA-256 checksum and see what Windows and Linux builds are planned. Free, open source and offline.",
  ],
  [
    "about.html",
    "/about.html",
    "About Filewirl — Private, open-source file tools",
    "Why Filewirl exists, how it keeps files on your computer, what works today and what does not, and who builds it. Apache-2.0 open source.",
  ],
  [
    "features.html",
    "/features.html",
    "Filewirl features — Offline tools for images, PDFs, documents, archives and media",
    "Every Filewirl tool with its formats: images, PDFs, Word and OpenDocument files, slides, spreadsheets and data, ZIP and 7Z archives, audio, video and file utilities, and what the published preview includes.",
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
  // The FAQ structured data is read from the visible questions, so the two
  // can never disagree.
  const plain = (t) =>
    t
      .replace(/<[^>]+>/g, "")
      .replace(/&amp;/g, "&")
      .replace(/\s+/g, " ")
      .trim();
  const faqBlock = html.match(/<div class="faq-list" id="faq">([\s\S]*?)<\/div>/);
  const faq = faqBlock
    ? [
        ...faqBlock[1].matchAll(
          /<details><summary>([\s\S]*?)<\/summary><p>([\s\S]*?)<\/p><\/details>/g,
        ),
      ].map((m) => [plain(m[1]), plain(m[2])])
    : [];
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
      ? faq.length
        ? [
            {
              "@type": "FAQPage",
              "@id": `${origin}/#faq`,
              mainEntity: faq.map(([name, text]) => ({
                "@type": "Question",
                name,
                acceptedAnswer: { "@type": "Answer", text },
              })),
            },
          ]
        : []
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
                name: { "/features.html": "Features", "/download.html": "Download", "/about.html": "About" }[path],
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
