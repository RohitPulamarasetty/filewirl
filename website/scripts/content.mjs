// Documentation, FAQ, changelog and comparison pages, generated from
// pages.json. Text may hold [label](/path or https://address) links and the
// placeholders {version} (the published release in downloads.json) and
// {toolCount} (the app's tool registry, as published in features.json).
import { readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { escape, readShell } from "./guides.mjs";
import { screenshot } from "./blog.mjs";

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
    // Upcoming tools are listed on the features page but are not yet offered.
    const tools = category.tools.filter((t) => t.status === "source");
    const formats = [...new Set(tools.flatMap((t) => inputs.get(t.id)).map((f) => (f === "heic" ? heicLabel : FORMATS[f]) ?? f.toUpperCase()))];
    return [`<a href="/features?category=${category.id}">${escape(category.name)}</a>`, String(tools.length), escape(formats.join(", "))];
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

// Sections other pages link to carry their own id.
const anchor = (s, index) => s.id ?? `s${index}`;

function section(s, index, catalogue, capabilities, releasePage = false) {
  const parts = [];
  for (const p of s.paragraphs ?? []) parts.push(`<p>${inline(p)}</p>`);
  if (s.steps) parts.push(`<ol class="steps">${s.steps.map((x) => `<li>${inline(x)}</li>`).join("")}</ol>`);
  if (s.list) parts.push(`<ul>${s.list.map((x) => `<li>${inline(x)}</li>`).join("")}</ul>`);
  for (const p of s.after ?? []) parts.push(`<p>${inline(p)}</p>`);
  if (s.table) parts.push(table(s.table.head, s.table.rows.map((r) => r.map(inline)), s.table.matrix === true));
  if (s.shot) parts.push(screenshot(...s.shot));
  if (s.formats) parts.push(formatTable(catalogue, capabilities));
  if (s.faq) parts.push(`<div class="faq-list">${s.faq.map(([q, a]) => `<details><summary>${escape(q)}</summary><p>${inline(a)}</p></details>`).join("")}</div>`);
  if (s.cards) parts.push(`<ul class="compare-list">${s.cards.map(([href, name, text]) => `<li><a href="${escape(href)}">${escape(name)}</a><p>${escape(text)}</p></li>`).join("")}</ul>`);
  if (s.links) parts.push(`<ul>${s.links.map(([label, href]) => `<li>${inline(`[${label}](${href})`)}</li>`).join("")}</ul>`);
  return `      <section class="section content-section${releasePage ? " release-entry" : ""}" aria-labelledby="${anchor(s, index)}">
        <div class="wrap-wide prose-wide">
          <h2 id="${anchor(s, index)}">${escape(s.heading)}</h2>
          ${parts.join("\n          ")}
        </div>
      </section>`;
}

// Compact route-specific visual explanations; no extra runtime assets or scripts.
function editorialVisual(page) {
  if (page.slug === "docs") return `<figure class="hero-visual docs-visual">
    <picture><source data-scheme="dark" media="(prefers-color-scheme: dark)" srcset="assets/shots/studio-home-dark-960.webp" /><source data-scheme="light" media="(prefers-color-scheme: light)" srcset="assets/shots/studio-home-light-960.webp" /><img src="assets/shots/studio-home-light-960.webp" width="960" height="521" alt="Studio’s file workspace and tool categories." decoding="async" /></picture>
    <figcaption>Filewirl Studio</figcaption></figure>`;
  if (page.slug === "wirl") return `<div class="hero-visual wirl-visual">${screenshot("wirl", "The Wirl wheel open on a photo, offering WebP, Compress, PNG, Make PDF, Resize and More tools.", "Wirl on a photo")}</div>`;
  if (page.slug === "studio") return `<div class="hero-visual docs-visual">${screenshot("studio-editor", "Converting images in Filewirl Studio, with the preview on the left and the settings on the right.", "Convert images in Studio")}</div>`;
  if (page.slug === "support") return "";
  if (page.slug === "faq") return `<div class="hero-visual faq-visual" aria-hidden="true"><div class="answer-bubble question-bubble">?</div><div class="answer-bubble reply-bubble">✓</div><span class="answer-line"></span><span class="answer-line"></span></div>`;
  if (page.slug === "changelog") return `<div class="hero-visual history-visual" aria-hidden="true"><div class="history-track">${page.sections.filter(s => s.heading.startsWith("Version ")).slice(0, 2).map(s => `<span class="history-node">${escape(s.heading.split(",")[0])}</span>`).join("")}</div><img src="/assets/filewirl-96.png" width="72" height="72" alt="" /></div>`;
  const desktopAlternative = ["filewirl-vs-pdf24", "offline-file-converters"].includes(page.slug);
  return `<div class="hero-visual compare-visual" aria-hidden="true"><div class="compare-path local-path"><span class="visual-file">File</span><span class="path-arrow">→</span><span class="visual-computer"><img src="/assets/filewirl-96.png" width="40" height="40" alt="" />Local</span></div><div class="compare-path hosted-path"><span class="visual-file">File</span><span class="path-arrow">→</span><span class="visual-cloud">${desktopAlternative ? "Desktop" : "Hosted"}</span></div></div>`;
}

function render(page, shell, catalogue, capabilities, pages) {
  // Comparisons link to each other, so none depends on one page to be found.
  const peers = page.parent?.[1] === "/compare" ? pages.filter((p) => p !== page && p.parent?.[1] === "/compare") : [];
  const contents = page.sections.map((s, i) => `<li><a href="#${anchor(s, i)}">${escape(s.heading)}</a></li>`).join("");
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
    <link rel="icon" href="assets/favicon-96.png" type="image/png" />
    <script src="theme.js"></script>
    <link rel="stylesheet" href="styles.css" />
    <script src="site.js" defer></script>
  </head>
  <body>
${shell.header.replace(new RegExp(`(<a href="/${page.slug}")`), '$1 aria-current="page"')}
    <main id="main" class="editorial-page editorial-${page.slug}">
      <section class="page-hero illustrated-hero editorial-hero" aria-labelledby="page-title">
        <div class="wrap-wide">
          <nav class="breadcrumb" aria-label="Breadcrumb">${trail.join(" / ")}</nav>
          <h1 id="page-title">${escape(page.heading)}</h1>
          <p class="lede">${inline(page.lede)}</p>
          ${editorialVisual(page)}
        </div>
      </section>
      <div class="wrap-wide editorial-layout">
        <nav class="article-index" aria-label="On this page">
          <h2>On this page</h2>
          <ul>${contents}</ul>
          <div class="article-shortcuts"><a href="/features#guides">Browse task guides</a><a href="/download">Get Filewirl</a></div>
        </nav>
        <div class="editorial-body">
${page.sections.map((s, i) => section(s, i, catalogue, capabilities, releasePage && s.heading.startsWith("Version "))).join("\n")}${peers.length ? `
          <nav class="section content-section" aria-labelledby="peers-title"><div class="wrap-wide prose-wide"><h2 id="peers-title">Other comparisons</h2><ul>${peers.map((p) => `<li><a href="/${p.slug}">${escape(p.link)}</a></li>`).join("")}</ul></div></nav>` : ""}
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
  for (const page of pages) await writeFile(resolve(output, `${page.slug}.html`), render(page, shell, catalogue, capabilities, pages));
  const notes = resolve(output, "llms.txt");
  const marker = /(<!-- pages:start -->)[\s\S]*?(<!-- pages:end -->)/;
  const links = pages.map((p) => `- [${p.link}](${origin}/${p.slug}): ${p.description}`).join("\n");
  await writeFile(notes, (await readFile(notes, "utf8")).replace(marker, (_, start, end) => `${start}\n${links}\n${end}`));
  return pages;
}
