// Task pages ("guides"), generated from guides.json. The header and footer are
// taken from about.html, so navigation is only written once.
import { readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";

export const escape = (value) =>
  value.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/** The banner that closes every page except the home and download pages. */
export const closing = `<section class="section" aria-label="Get Filewirl">
        <div class="wrap-wide">
          <div class="cta cta-compact"><h2>Get Filewirl.</h2><p>Free and open source. Your files stay on your computer.</p><div class="hero-actions"><a class="button button-primary" href="/download">Download Filewirl</a><a class="button button-ghost action-arrow" href="/features">Explore every tool</a></div></div>
        </div>
      </section>`;

export async function readGuides(source) {
  return JSON.parse(await readFile(resolve(source, "guides.json"), "utf8"));
}

const guideThemes = {
  Images: ["image", "IMG", "PHOTO"],
  PDF: ["pdf", "PDF", "PDF"],
  "Documents and data": ["document", "DOC", "DATA"],
  "Audio, video and archives": ["media", "MEDIA", "FILE"],
  "Files and utilities": ["utility", "FILE", "FILE"],
};
function render(guide, guides, shell) {
  const [family, input, output] = guideThemes[guide.group] ?? guideThemes["Files and utilities"];
  const related = guide.related.map((slug) => {
    const other = guides.find((g) => g.slug === slug);
    if (!other) throw Error(`${guide.slug} links to a missing guide: ${slug}`);
    return `<li><a href="/${other.slug}">${escape(other.link)}</a></li>`;
  });
  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta name="theme-color" content="#0d0e11" />
    <meta name="description" content="${escape(guide.description)}" />
    <title>${escape(guide.title)}</title>
    <link rel="icon" href="assets/filewirl.ico" sizes="any" />
    <link rel="icon" href="assets/favicon-96.png" type="image/png" />
    <script src="theme.js"></script>
    <link rel="stylesheet" href="styles.css" />
    <script src="site.js" defer></script>
  </head>
  <body>
${shell.header}
    <main id="main" class="task-guide guide-${family}">
      <section class="page-hero illustrated-hero guide-hero" aria-labelledby="guide-title">
        <div class="wrap-wide">
          <nav class="breadcrumb" aria-label="Breadcrumb"><a href="/">Filewirl</a> / <a href="/features#guides">Guides</a> / <span aria-current="page">${escape(guide.link)}</span></nav>
          <h1 id="guide-title">${escape(guide.heading)}</h1>
          <p class="lede">${escape(guide.lede)}</p>
          <nav class="guide-jumps" aria-label="Jump to guide section"><a href="#steps-title">Steps</a><a href="#guide-details">Details</a><a href="#questions-title">Questions</a><a href="#related-title">Related tasks</a></nav>
          <p class="guide-cta"><a class="button button-primary" href="/download">Download Filewirl</a></p>
          <div class="hero-visual guide-visual" aria-hidden="true"><div class="guide-file-pair"><span class="visual-file guide-input">${input}</span><span class="guide-connector"><img src="/assets/filewirl-96.png" width="48" height="48" alt="" /></span><span class="visual-file guide-output">${output}</span></div><div class="guide-device-label">On your computer</div></div>
        </div>
      </section>
      <section class="section" aria-label="At a glance">
        <div class="wrap-wide">
          <dl class="spec-list">
${guide.facts.map(([name, text]) => `            <div><dt>${escape(name)}</dt><dd>${escape(text)}</dd></div>`).join("\n")}
          </dl>
        </div>
      </section>
      <section class="section" aria-labelledby="steps-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="steps-title">How to do it</h2></div>
          <ol class="steps">
${guide.steps.map((step) => `            <li>${escape(step)}</li>`).join("\n")}
          </ol>
        </div>
      </section>
      <section class="section" id="guide-details" aria-label="Good to know">
        <div class="wrap-wide guide-details">
${guide.details.map(([heading, text]) => `          <div class="prose"><h2>${escape(heading)}</h2><p>${escape(text)}</p></div>`).join("\n")}
        </div>
      </section>
      <section class="section" aria-labelledby="questions-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="questions-title">Questions</h2></div>
          <div class="faq-list">
${guide.questions.map(([question, answer]) => `            <details><summary>${escape(question)}</summary><p>${escape(answer)}</p></details>`).join("\n")}
          </div>
        </div>
      </section>
      <section class="section" aria-labelledby="related-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="related-title">Related tasks</h2></div>
          <ul class="guide-links">
            ${related.join("\n            ")}
          </ul>
        </div>
      </section>
      ${closing}
    </main>
${shell.footer}
  </body>
</html>
`;
}

/** The list of every guide, placed in features.html between its markers. */
function index({ groups, guides }) {
  return groups
    .map((group) => {
      const items = guides
        .filter((g) => g.group === group)
        .map((g) => `<li><a href="/${g.slug}">${escape(g.link)}</a></li>`)
        .join("");
      return `<div><h3>${escape(group)}</h3><ul>${items}</ul></div>`;
    })
    .join("");
}

/** Header and footer are written once, in about.html. */
export async function readShell(source) {
  const about = await readFile(resolve(source, "about.html"), "utf8");
  return {
    header: about.match(/ *<a class="skip-link"[\s\S]*?<\/header>/)[0].replace(/ aria-current="page"/g, ""),
    footer: about.match(/ *<footer class="site-footer">[\s\S]*?<\/footer>/)[0],
  };
}

export async function writeGuides(source, output, origin) {
  const data = await readGuides(source);
  const shell = await readShell(source);
  for (const guide of data.guides)
    await writeFile(resolve(output, `${guide.slug}.html`), render(guide, data.guides, shell));
  const features = resolve(output, "features.html");
  const html = await readFile(features, "utf8");
  const marker = /(<!-- guides:start -->)[\s\S]*?(<!-- guides:end -->)/;
  if (!marker.test(html)) throw Error("features.html needs the guides markers.");
  await writeFile(features, html.replace(marker, (_, start, end) => `${start}${index(data)}${end}`));
  const notes = resolve(output, "llms.txt");
  const links = data.guides.map((g) => `- [${g.link}](${origin}/${g.slug}): ${g.description}`).join("\n");
  const text = await readFile(notes, "utf8");
  await writeFile(notes, text.replace(marker, (_, start, end) => `${start}\n${links}\n${end}`));
  return data.guides;
}
