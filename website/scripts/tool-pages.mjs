// One reference page per tool, under /tools/. Names, formats and status come from
// features.json (generated from the app's tool registry); the explanations are in
// tool-pages/*.txt. A tool without its own text, or text without a tool, stops
// the build, so the page list can never drift from the app.
import { mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { closing, escape, readShell } from "./guides.mjs";

export const slug = (name) => name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

/** Parses the "## id" blocks of the text files: U uses, S steps, O settings
    ("name = explanation"), E an example ("file | settings | result"), L limits,
    T problems and what to do ("message = fix"; one in “quotes” is the app's own
    wording, which scripts/check-guides.mjs looks up), R related tools, Q
    questions. "V: 0.8.0 | summary"
    marks text describing options that arrive with that version. Until it is
    published the page says so, and summaries elsewhere use the one given here. */
export async function readToolText(source) {
  const folder = resolve(source, "tool-pages");
  const text = new Map();
  for (const file of (await readdir(folder)).filter((f) => f.endsWith(".txt")).sort()) {
    for (const block of (await readFile(resolve(folder, file), "utf8")).split(/^## /m).slice(1)) {
      const [id, intro, ...rows] = block.trim().split("\n");
      const list = (key) => rows.filter((r) => r.startsWith(`${key}: `)).flatMap((r) => r.slice(3).split(" | "));
      const faq = rows.filter((r) => r.startsWith("Q: ")).map((r) => {
        const at = r.indexOf("? ");
        if (at < 0) throw Error(`${id}: a question needs "? " before its answer`);
        return [r.slice(3, at + 1), r.slice(at + 2)];
      });
      const pairs = (key) => list(key).map((row) => {
        const at = row.indexOf(" = ");
        if (at < 0) throw Error(`${id}: ${key} needs " = " before its explanation`);
        return [row.slice(0, at), row.slice(at + 3)];
      });
      const [options, problems, example] = [pairs("O"), pairs("T"), list("E")];
      const entry = { intro, options, problems, example, related: list("R"), uses: list("U"), steps: list("S"), limits: list("L"), faq, since: list("V")[0], released: list("V")[1] };
      if (text.has(id) || !intro || !entry.uses.length || !entry.steps.length || !entry.options.length || !entry.limits.length || !problems.length || example.length !== 3 || !entry.related.length || !faq.length) throw Error(`Tool text for ${id} is incomplete or repeated`);
      text.set(id, entry);
    }
  }
  return text;
}

const NAMES = { jpeg: "JPG", jpg: "JPG", webp: "WebP", jxl: "JPEG XL", jp2: "JPEG 2000", md: "Markdown", txt: "Text", any_regular_file: "Any file" };
const formats = (inputs) => [...new Set(inputs.map((f) => NAMES[f] ?? f.toUpperCase()))].join(", ");

/** What a tool needs from the system, worked out from the formats it handles.
    The facts are the ones in docs/media-formats.md and docs/platforms.md. */
function systems(tool) {
  const reads = (f) => tool.inputs.includes(f);
  const writes = (word) => new RegExp(`\\b${word}\\b`).test(tool.output);
  const notes = [];
  if (tool.id === "ocr") notes.push(["macOS", "Uses the text recognition built into macOS."], ["Windows", "Uses Windows' own, for the languages you have added in Settings."], ["Linux", "English is included. Install Tesseract from your distribution for other languages."]);
  if (reads("heic")) {
    const also = writes("HEIC") ? "opens and saves" : "opens";
    notes.push(["HEIC on macOS", `${also[0].toUpperCase()}${also.slice(1)} without anything extra.`], ["HEIC on Windows", "Needs HEIF Image Extensions and HEVC Video Extensions from the Microsoft Store."], ["HEIC on Linux", `Needs libheif with its HEVC plugins, such as libheif-plugin-libde265${writes("HEIC") ? " (opening) and libheif-plugin-x265 (saving)" : ""} on Ubuntu and Debian.`]);
  }
  if (reads("mp4") && !["media-strip", "video-mute", "subtitle-extract"].includes(tool.id)) {
    notes.push(["MP4 and MOV on macOS", writes("MP4") || tool.id === "video-add-audio" ? "Opened and saved with Apple's own codecs. Exact quality, bitrate or size needs FFmpeg." : "Opened with Apple's own codecs."]);
    notes.push(["MP4 and MOV on Windows", "Uses Windows' own codecs. HEVC video needs HEVC Video Extensions from the Microsoft Store."]);
    notes.push(["MP4 and MOV on Linux", "H.264 and HEVC video needs FFmpeg from your distribution. WebM and MKV with open codecs work without it."]);
  }
  if (writes("M4A") || writes("AAC")) notes.push(["Saving M4A and AAC", "Built into macOS and Windows. Linux needs FFmpeg; MP3, Opus and FLAC work everywhere."]);
  return notes.length ? notes : [["macOS, Windows and Linux", "Works the same on all three. Nothing else to install."]];
}

/** Under /tools/ every shared link and picture has to start at the site root. */
export const rooted = (html) => html.replace(/\b(href|src)="(?!https?:|\/|#|mailto:|data:)/g, '$1="/');

/** Tools the wheel offers for matching files, from crates/core/src/wirl.rs. The
    rest open from Studio, which More tools reaches with the same files. */
const IN_WIRL = new Set("convert compress resize crop rotate combine images-pdf animation video-gif-edit pdf-merge pdf-unlock pdf-repair pdf-organize pdf-compress pdf-sign pdf-images pdf-split pdf-rotate document-convert document-merge slides-convert sheet-convert sheet-merge csv-merge data-convert data-format archive-create archive-extract archive-convert audio-convert audio-merge video-convert video-audio video-frames video-add-audio media-strip subtitle-convert subtitle-add file-join qr-create barcode-create".split(" "));

function description(tool, entry, soon) {
  const full = entry.awaits ? entry.released : tool.description;
  const about = full.length > 100 ? full.slice(0, full.indexOf(". ") + 1 || 100) : full;
  const text = `${about} ${soon ? `Planned for Filewirl ${soon}, not yet released.` : "Free offline desktop tool; files stay on your computer."}`;
  const filled = (t) => (t.length >= 110 ? t : `${t} Open source for macOS, Windows and Linux.`);
  if (text.length > 160) return filled(`${tool.name} on your computer: ${soon ? `planned for Filewirl ${soon}, not yet released` : "free and offline"}. No uploads and no account needed.`);
  return filled(text);
}

/** Search results cut long titles, so the longest names drop the description. */
const title = (tool) => [`${tool.name}: free offline tool | Filewirl`, `${tool.name} | Filewirl`].find((t) => t.length <= 60);

function render(tool, category, entry, related, shell, soon) {
  const list = (items) => items.map((item) => `              <li>${escape(item)}</li>`).join("\n");
  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta name="theme-color" content="#0d0e11" />
    <meta name="description" content="${escape(description(tool, entry, soon))}" />
    <title>${escape(title(tool))}</title>
    <link rel="icon" href="/assets/filewirl.ico" sizes="any" />
    <link rel="icon" href="/assets/favicon-96.png" type="image/png" />
    <script src="/theme.js"></script>
    <link rel="stylesheet" href="/styles.css" />
    <script src="/site.js" defer></script>
  </head>
  <body>
${rooted(shell.header)}
    <main id="main" class="task-guide tool-reference">
      <section class="page-hero illustrated-hero tool-hero" aria-labelledby="tool-title" style="--group:${category.hue}">
        <div class="wrap-wide">
          <nav class="breadcrumb" aria-label="Breadcrumb"><a href="/">Filewirl</a> / <a href="/features">Tools</a> / <a href="/features?category=${category.id}">${escape(category.name)}</a> / <span aria-current="page">${escape(tool.name)}</span></nav>
          <h1 id="tool-title">${escape(tool.name)}</h1>
          <p class="lede">${escape(entry.intro)}</p>
${soon ? `          <p class="tool-soon"><strong>Coming in Filewirl ${soon}.</strong> This tool is not in the current download.</p>\n` : entry.awaits ? `          <p class="tool-soon"><strong>Some options described here arrive in Filewirl ${entry.awaits}.</strong> The current download has the basic tool.</p>\n` : ""}          <p class="guide-cta">${soon ? `<a class="button button-ghost" href="/changelog">See what is released</a>` : `<a class="button button-primary" href="/download">Download Filewirl</a>${tool.guide ? ` <a class="button button-ghost" href="/${tool.guide}">Step-by-step guide</a>` : ""}`}</p>
          <div class="hero-visual tool-visual" aria-hidden="true"><span class="tool-operation-icon tool-hero-icon">${tool.icon_svg.replaceAll("op-sheen-row-", "op-sheen-hero-")}</span><div class="guide-device-label">On your computer</div></div>
        </div>
      </section>
      <section class="section" aria-label="At a glance">
        <div class="wrap-wide">
          <dl class="spec-list">
            <div><dt>Accepts</dt><dd>${escape(formats(tool.inputs))}</dd></div>
            <div><dt>Produces</dt><dd>${escape(tool.output)}</dd></div>
            <div><dt>Where it runs</dt><dd>In the Filewirl desktop app on macOS, Windows and Linux. It is not an online converter.</dd></div>
            <div><dt>Studio and Wirl</dt><dd>${IN_WIRL.has(tool.id) ? `In Studio. <a href="/wirl">Wirl</a>, the quick-action wheel, also offers it for files that suit it.` : `In Studio. From <a href="/wirl">Wirl</a>, choose More tools to open your files there.`}</dd></div>
            <div><dt>Your files</dt><dd>Processed on your computer, with no upload and no account.</dd></div>
          </dl>
        </div>
      </section>
      <section class="section" aria-labelledby="uses-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="uses-title">When to use it</h2></div>
          <ul class="tool-list">
${list(entry.uses)}
          </ul>
        </div>
      </section>
      <section class="section" aria-labelledby="steps-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="steps-title">How to use it</h2></div>
          <ol class="steps">
${list(entry.steps)}
          </ol>
        </div>
      </section>
      <section class="section" aria-labelledby="example-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="example-title">Example</h2></div>
          <dl class="spec-list tool-example">
            <div><dt>You have</dt><dd>${escape(entry.example[0])}</dd></div>
            <div><dt>You choose</dt><dd>${escape(entry.example[1])}</dd></div>
            <div><dt>You get</dt><dd>${escape(entry.example[2])}</dd></div>
          </dl>
        </div>
      </section>
      <section class="section" aria-labelledby="options-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="options-title">Settings you can change</h2></div>
          <dl class="tool-options">
${entry.options.map(([name, text]) => `            <div><dt>${escape(name)}</dt><dd>${escape(text[0].toUpperCase() + text.slice(1))}</dd></div>`).join("\n")}
          </dl>
        </div>
      </section>
      <section class="section" aria-labelledby="limits-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="limits-title">Good to know</h2></div>
          <ul class="tool-list">
${list(entry.limits)}
          </ul>
        </div>
      </section>
      <section class="section" aria-labelledby="problems-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="problems-title">If something goes wrong</h2></div>
          <dl class="tool-problems">
${entry.problems.map(([what, fix]) => `            <div><dt>${escape(what)}</dt><dd>${escape(fix[0].toUpperCase() + fix.slice(1))}</dd></div>`).join("\n")}
          </dl>
        </div>
      </section>
      <section class="section" aria-labelledby="systems-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="systems-title">On your system</h2></div>
          <dl class="tool-options">
${systems(tool).map(([name, text]) => `            <div><dt>${escape(name)}</dt><dd>${escape(text)}</dd></div>`).join("\n")}
          </dl>
        </div>
      </section>
      <section class="section" aria-labelledby="questions-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="questions-title">Questions</h2></div>
          <div class="faq-list">
${entry.faq.map(([q, a]) => `            <details><summary>${escape(q)}</summary><p>${escape(a)}</p></details>`).join("\n")}
          </div>
        </div>
      </section>
      <section class="section" aria-labelledby="related-title">
        <div class="wrap-wide split">
          <div class="section-head"><h2 id="related-title">Related tools</h2></div>
          <ul class="guide-links">
${related.map((other) => `            <li><a href="/tools/${slug(other.name)}">${escape(other.name)}</a></li>`).join("\n")}
          </ul>
        </div>
      </section>
      ${closing}
    </main>
${rooted(shell.footer)}
  </body>
</html>
`.replace(/^[ \t]+$/gm, "");
}

/** Whether version `a` comes before version `b`. */
function older(a, b) {
  const [x, y] = [a, b].map((v) => v.split(".").map(Number));
  const at = x.findIndex((n, i) => n !== y[i]);
  return at >= 0 && x[at] < y[at];
}

/** Writes every tool page and returns what the discovery step needs for each. */
export async function writeToolPages(source, output, origin) {
  const catalogue = JSON.parse(await readFile(resolve(source, "features.json"), "utf8"));
  const text = await readToolText(source);
  const shell = await readShell(source);
  const published = JSON.parse(await readFile(resolve(source, "downloads.json"), "utf8")).platforms[0].artifacts[0].version;
  const all = catalogue.categories.flatMap((category) => category.tools.map((tool) => ({ tool, category })));
  const missing = all.filter(({ tool }) => !text.has(tool.id)).map(({ tool }) => tool.id);
  const extra = [...text.keys()].filter((id) => !all.some(({ tool }) => tool.id === id));
  if (missing.length || extra.length) throw Error(`Tool pages out of step with the registry. No text: ${missing}. No tool: ${extra}.`);
  const plan = Object.entries(JSON.parse(await readFile(resolve(source, "upcoming-tools.json"), "utf8")));
  const comingIn = (id) => {
    const found = plan.find(([, ids]) => ids.includes(id));
    if (!found) throw Error(`${id} is upcoming but no version in upcoming-tools.json brings it`);
    return found[0];
  };
  await mkdir(resolve(output, "tools"), { recursive: true });
  const pages = [];
  for (const { tool, category } of all) {
    const entry = text.get(tool.id);
    entry.awaits = entry.since && older(published, entry.since) ? entry.since : null;
    // The version that brings it, or null once it is out.
    const soon = tool.status === "upcoming" ? comingIn(tool.id) : null;
    // The ones that belong with it first, then neighbours in the same category,
    // so every page is linked from others.
    const peers = category.tools.filter((t) => soon || t.status !== "upcoming");
    const at = Math.max(0, peers.findIndex((t) => t.id === tool.id));
    const chosen = entry.related.map((id) => all.find((a) => a.tool.id === id)?.tool ?? Error(`${tool.id}: no related tool ${id}`));
    const wrong = chosen.find((t) => t instanceof Error);
    if (wrong) throw wrong;
    const near = [1, 2, 3, 4].map((step) => peers[(at + step) % peers.length]);
    const related = [...chosen, ...near].filter((t, i, list) => t.id !== tool.id && (soon || t.status !== "upcoming") && list.indexOf(t) === i).slice(0, 5);
    const path = `/tools/${slug(tool.name)}`;
    await writeFile(resolve(output, `${path.slice(1)}.html`), render(tool, category, entry, related, shell, soon));
    pages.push({ file: `${path.slice(1)}.html`, path, link: tool.name, soon, summary: entry.awaits ? entry.released : entry.intro, details: { heading: `How to use ${tool.name}`, lede: entry.intro, steps: entry.steps, questions: entry.faq }, parent: ["Tools", "/features"] });
  }
  const notes = resolve(output, "llms.txt");
  const marker = /(<!-- tools:start -->)[\s\S]*?(<!-- tools:end -->)/;
  const links = pages.filter((p) => !p.soon).map((p) => `- [${p.link}](${origin}${p.path}): ${p.summary}`).join("\n");
  const current = await readFile(notes, "utf8");
  await writeFile(notes, marker.test(current) ? current.replace(marker, (_, start, end) => `${start}\n${links}\n${end}`) : `${current.trimEnd()}\n\n## Tools\n\n<!-- tools:start -->\n${links}\n<!-- tools:end -->\n`);
  return pages;
}
