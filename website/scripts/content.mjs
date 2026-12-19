// Documentation, FAQ, changelog and comparison pages, generated from
// pages.json. Text may hold [label](/path or https://address) links and the
// placeholders {version} (the published release in downloads.json) and
// {toolCount} (the app's tool registry, as published in features.json).
import { readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { escape, readShell } from "./guides.mjs";

export async function readPages(source) {
  return JSON.parse(await readFile(resolve(source, "pages.json"), "utf8"));
}

const inline = (text) =>
  escape(text).replace(/\[([^\]]+)\]\(((?:\/|https:\/\/)[^)\s]*)\)/g, (_, label, href) =>
    href.startsWith("/") ? `<a href="${href}">${label}</a>` : `<a href="${href}" target="_blank" rel="noopener noreferrer">${label}</a>`);

const FORMATS = { jpeg: "JPG", webp: "WebP", jxl: "JPEG XL", jp2: "JPEG 2000", alac: "Apple Lossless", any_regular_file: "any file" };

function formatTable(catalogue, capabilities) {
  const heicPlatforms = capabilities?.imageFormats?.heic;
  const heicLabel = !heicPlatforms ? "HEIC (check system requirements)" : heicPlatforms.length === 3 ? "HEIC" : `HEIC (${heicPlatforms.join(", ")} only)`;
  const inputs = new Map(catalogue.studio_tools.map((t) => [t.id, t.input_formats]));
  const rows = catalogue.categories.map((category) => {
    const formats = [...new Set(category.tools.flatMap((t) => inputs.get(t.id)))].map((f) => (f === "heic" ? heicLabel : FORMATS[f]) ?? f.toUpperCase());
    return [`<a href="/features?category=${category.id}">${escape(category.name)}</a>`, String(category.tools.length), escape(formats.join(", "))];
  });
  return table(["Category", "Tools", "Opens"], rows);
}

/** Cells are already HTML. The first column heads each row. */
function table(head, rows, matrix = false) {
  const status = (c) => {
    const match = c.match(/^([✓×—]) (.+)$/);
    if (!match) return c;
    const kind = {"✓":"yes","×":"no","—":"partial"}[match[1]];
    return `<span class="comparison-status status-${kind}"><b aria-hidden="true">${match[1]}</b><span>${match[2]}</span></span>`;
  };
  const header = head.map((h) => (h ? `<th scope="col">${escape(h)}</th>` : "<td></td>")).join("");
  const body = rows
    .map(([first, ...rest]) => `<tr><th scope="row">${first}</th>${rest.map((c, i) => `<td data-label="${escape(head[i + 1])}">${matrix ? status(c) : c}</td>`).join("")}</tr>`)
    .join("\n              ");
  return `<div class="table-scroll${matrix ? " feature-matrix" : ""}"><table class="data-table">
            <thead><tr>${header}</tr></thead>
            <tbody>
              ${body}
            </tbody>
          </table></div>`;
}

function section(s, index, catalogue, capabilities, releasePage = false) {
  const parts = [];
  for (const p of s.paragraphs ?? []) parts.push(`<p>${inline(p)}</p>`);
  if (s.steps) parts.push(`<ol class="steps">${s.steps.map((x) => `<li>${inline(x)}</li>`).join("")}</ol>`);
  if (s.list) parts.push(`<ul>${s.list.map((x) => `<li>${inline(x)}</li>`).join("")}</ul>`);
  if (s.table) parts.push(table(s.table.head, s.table.rows.map((r) => r.map(inline)), s.table.matrix === true));
  if (s.formats) parts.push(formatTable(catalogue, capabilities));
  if (s.faq) parts.push(`<div class="faq-list">${s.faq.map(([q, a]) => `<details><summary>${escape(q)}</summary><p>${inline(a)}</p></details>`).join("")}</div>`);
  if (s.cards) parts.push(`<ul class="compare-list">${s.cards.map(([href, name, text]) => `<li><a href="${escape(href)}">${escape(name)}</a><p>${escape(text)}</p></li>`).join("")}</ul>`);
  if (s.links) parts.push(`<ul>${s.links.map(([label, href]) => `<li>${inline(`[${label}](${href})`)}</li>`).join("")}</ul>`);
  return `      <section class="section content-section${releasePage ? " release-entry" : ""}" aria-labelledby="s${index}">
        <div class="wrap-wide prose-wide">
          <h2 id="s${index}">${escape(s.heading)}</h2>
          ${parts.join("\n          ")}
        </div>
      </section>`;
}

function render(page, shell, catalogue, capabilities) {
  const contents = page.sections.map((s, i) => `<li><a href="#s${i}">${escape(s.heading)}</a></li>`).join("");
  const releasePage = page.slug === "changelog";
  const trail = [`<a href="/">Filewirl</a>`, ...(page.parent ? [`<a href="${page.parent[1]}">${escape(page.parent[0])}</a>`] : []), `<span aria-current="page">${escape(page.link)}</span>`];
  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta name="theme-color" content="#0d0e11" />
    <meta name="description" content="${escape(page.description)}" />
    <title>${escape(page.title)}</title>
    <link rel="icon" href="assets/filewirl.ico" sizes="any" />
    <link rel="icon" href="assets/filewirl-96.png" type="image/png" />
    <script src="theme.js"></script>
    <link rel="stylesheet" href="styles.css" />
    <script src="site.js" defer></script>
  </head>
  <body>
${shell.header.replace(new RegExp(`(<a href="/${page.slug}")`), '$1 aria-current="page"')}
    <main id="main" class="editorial-page editorial-${page.slug}">
      <section class="page-hero${["docs", "compare"].includes(page.slug) ? " illustrated-hero" : ""}" aria-labelledby="page-title">
        <div class="wrap-wide">
          <nav class="breadcrumb" aria-label="Breadcrumb">${trail.join(" / ")}</nav>
          <h1 id="page-title">${escape(page.heading)}</h1>
          <p class="lede">${inline(page.lede)}</p>
          ${["docs", "compare"].includes(page.slug) ? `<img class="file-orbit-art" src="/assets/art/file-orbit-640.webp" srcset="assets/art/file-orbit-320.webp 320w, assets/art/file-orbit-640.webp 640w" sizes="(max-width: 680px) 180px, 320px" width="640" height="427" alt="" loading="lazy" decoding="async" />` : ""}
        </div>
      </section>
      <div class="wrap-wide editorial-layout">
        <nav class="article-index" aria-label="On this page">
          <h2>On this page</h2>
          <ul>${contents}</ul>
          <div class="article-shortcuts"><a href="/features#guides">Browse task guides</a><a href="/download">Get Filewirl</a></div>
        </nav>
        <div class="editorial-body">
${page.sections.map((s, i) => section(s, i, catalogue, capabilities)).join("\n")}
        </div>
      </div>
      <section class="section content-section" aria-label="Get Filewirl">
        <div class="wrap-wide">
          <div class="cta cta-compact"><h2>Your next file task starts here.</h2><p>Free, open-source desktop tools. No file uploads.</p><div class="hero-actions"><a class="button button-primary" href="/download">Download Filewirl</a><a class="button button-ghost action-arrow" href="/features">Explore every tool</a></div></div>
        </div>
      </section>
    </main>
${shell.footer}
  </body>
</html>
`.replace(/^[ \t]+$/gm, "");
}

export async function writeContentPages(source, output, origin) {
  const downloads = JSON.parse(await readFile(resolve(source, "downloads.json"), "utf8"));
  const catalogue = JSON.parse(await readFile(resolve(source, "features.json"), "utf8"));
  const version = downloads.platforms.flatMap((p) => p.artifacts).find((a) => a.verified === true)?.version;
  if (!version) throw Error("downloads.json has no verified release to name.");
  const releaseCapabilities = JSON.parse(await readFile(resolve(source, "release-capabilities.json"), "utf8"));
  const capabilities = releaseCapabilities[version];
  if (capabilities && (!Array.isArray(capabilities.imageFormats?.heic) || !capabilities.imageFormats.heic.length)) {
    throw Error(`Release ${version} needs verified HEIC platform support in release-capabilities.json.`);
  }
  const raw = await readFile(resolve(source, "pages.json"), "utf8");
  const { pages } = JSON.parse(raw.replaceAll("{version}", version).replaceAll("{toolCount}", String(catalogue.studio_tools.length)));
  const shell = await readShell(source);
  for (const page of pages) await writeFile(resolve(output, `${page.slug}.html`), render(page, shell, catalogue, capabilities));
  const notes = resolve(output, "llms.txt");
  const marker = /(<!-- pages:start -->)[\s\S]*?(<!-- pages:end -->)/;
  const links = pages.map((p) => `- [${p.link}](${origin}/${p.slug}): ${p.description}`).join("\n");
  await writeFile(notes, (await readFile(notes, "utf8")).replace(marker, (_, start, end) => `${start}\n${links}\n${end}`));
  return pages;
}
