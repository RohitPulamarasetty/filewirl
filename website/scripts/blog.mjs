// The blog, generated from blog-posts/*.md: the index at /blog, one page per
// article, the RSS feed and the llms.txt entries. Each file starts with a few
// "name: value" lines between two "---" lines; the rest is a small, fixed
// subset of Markdown (see website/README.md). Anything the renderer does not
// know stops the build, so an article never goes out half formatted.
import { mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { closing, escape, readShell } from "./guides.mjs";
import { rooted, slug } from "./tool-pages.mjs";

const REQUIRED = ["title", "heading", "description", "summary", "category", "tags", "files", "published", "updated", "related"];
export const CATEGORIES = ["Guides", "Privacy", "Using Filewirl", "Explained"];
const DATE = /^\d{4}-\d{2}-\d{2}$/;
const day = (iso) => new Date(`${iso}T00:00:00Z`).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });

/** Newest first; articles of the same day keep the order of their "order" line. */
export async function readPosts(source) {
  const folder = resolve(source, "blog-posts");
  const posts = [];
  for (const file of (await readdir(folder)).filter((f) => f.endsWith(".md")).sort()) {
    const [, head, body] = (await readFile(resolve(folder, file), "utf8")).match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/) ?? [];
    if (!head) throw Error(`${file}: the article needs its "---" block`);
    const meta = Object.fromEntries(head.split("\n").map((line) => [line.slice(0, line.indexOf(":")), line.slice(line.indexOf(":") + 1).trim()]));
    for (const key of REQUIRED) if (!meta[key]) throw Error(`${file}: "${key}" is missing`);
    if (!CATEGORIES.includes(meta.category)) throw Error(`${file}: unknown category ${meta.category}`);
    if (!DATE.test(meta.published) || !DATE.test(meta.updated) || meta.updated < meta.published) throw Error(`${file}: check the dates`);
    const list = (value) => value.split(",").map((v) => v.trim()).filter(Boolean);
    const words = body.replace(/\]\([^)]*\)/g, " ").split(/\s+/).filter((w) => /\w/.test(w)).length;
    posts.push({ ...meta, order: Number(meta.order ?? 99), tags: list(meta.tags), related: list(meta.related), slug: file.slice(0, -3), body: body.trim(), words, minutes: Math.max(1, Math.round(words / 220)) });
  }
  posts.sort((a, b) => b.published.localeCompare(a.published) || a.order - b.order);
  for (const post of posts) for (const other of post.related) if (!posts.some((p) => p.slug === other)) throw Error(`${post.slug}: no related article ${other}`);
  return posts;
}

const inline = (text) =>
  escape(text)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\[([^\]]+)\]\(((?:\/|#|https:\/\/)[^)\s]*)\)/g, (_, label, href) =>
      href.startsWith("https:") ? `<a href="${href}" target="_blank" rel="noopener noreferrer">${label}</a>` : `<a href="${href}">${label}</a>`);

const SHOTS = { "studio-home": [960, 521], "studio-editor": [960, 521], "studio-search": [960, 521], wirl: [640, 640] };
/** A real screenshot in both appearances: "!name | alt text | caption". */
export function screenshot(name, alt, caption) {
  const size = SHOTS[name];
  if (!size || !alt || !caption) throw Error(`screenshot ${name}: needs a known name, alt text and a caption`);
  const file = (theme) => (name === "wirl" ? `/assets/shots/wirl-${theme}.webp` : `/assets/shots/${name}-${theme}-960.webp`);
  return `<figure class="article-shot${name === "wirl" ? " article-shot-wirl" : ""}"><picture><source data-scheme="dark" media="(prefers-color-scheme: dark)" srcset="${file("dark")}" /><source data-scheme="light" media="(prefers-color-scheme: light)" srcset="${file("light")}" /><img src="${file("light")}" width="${size[0]}" height="${size[1]}" alt="${escape(alt)}" loading="lazy" decoding="async" /></picture><figcaption>${escape(caption)}</figcaption></figure>`;
}

function table(lines) {
  const cells = (line) => line.replace(/^\||\|$/g, "").split("|").map((c) => c.trim());
  const [head, rule, ...rows] = lines.map(cells);
  if (!rule?.every((c) => /^-+$/.test(c)) || rows.some((r) => r.length !== head.length)) throw Error(`uneven table: ${lines[0]}`);
  return `<div class="table-scroll"><table class="data-table"><thead><tr>${head.map((h) => `<th scope="col">${inline(h)}</th>`).join("")}</tr></thead><tbody>${rows
    .map(([first, ...rest]) => `<tr><th scope="row">${inline(first)}</th>${rest.map((c, i) => `<td data-label="${escape(head[i + 1])}">${inline(c)}</td>`).join("")}</tr>`)
    .join("")}</tbody></table></div>`;
}

/** Blocks are separated by blank lines. Returns the HTML and the h2 list. */
export function renderBody(body) {
  const headings = [];
  const html = body.split(/\n{2,}/).map((block) => {
    const lines = block.split("\n");
    const every = (re) => lines.every((l) => re.test(l));
    if (/^```/.test(block)) return `<pre tabindex="0"><code>${escape(lines.slice(1, -1).join("\n"))}</code></pre>`;
    const heading = block.match(/^(##|###) (.+)$/);
    if (heading) {
      const id = slug(heading[2]);
      if (heading[1] === "##") headings.push([id, heading[2]]);
      const tag = heading[1] === "##" ? "h2" : "h3";
      return `<${tag} id="${id}">${inline(heading[2])}</${tag}>`;
    }
    if (block.startsWith("!")) return screenshot(...block.slice(1).split(" | "));
    if (every(/^- /)) return `<ul>${lines.map((l) => `<li>${inline(l.slice(2))}</li>`).join("")}</ul>`;
    if (every(/^\d+\. /)) return `<ol class="steps">${lines.map((l) => `<li>${inline(l.replace(/^\d+\. /, ""))}</li>`).join("")}</ol>`;
    if (every(/^\|/)) return table(lines);
    if (every(/^> /)) return `<p class="article-answer">${inline(lines.map((l) => l.slice(2)).join(" "))}</p>`;
    if (/^[#!|>]|^[-*] /m.test(block)) throw Error(`cannot format: ${block.slice(0, 80)}`);
    return `<p>${inline(lines.join(" "))}</p>`;
  });
  return { html: html.join("\n          "), headings };
}

const head = (title, description, extra = "") => `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta name="theme-color" content="#0d0e11" />
    <meta name="description" content="${escape(description)}" />
    <title>${escape(title)}</title>
    <link rel="icon" href="/assets/filewirl.ico" sizes="any" />
    <link rel="icon" href="/assets/favicon-96.png" type="image/png" />
    <script src="/theme.js"></script>
    <link rel="stylesheet" href="/styles.css" />
    <script src="/site.js" defer></script>${extra}
  </head>`;

/** Two files and the logo between them, as on the task guides. */
const files = (from, to) => `<div class="hero-visual guide-visual" aria-hidden="true"><div class="guide-file-pair"><span class="visual-file guide-input">${escape(from)}</span><span class="guide-connector"><img src="/assets/filewirl-96.png" width="48" height="48" alt="" /></span><span class="visual-file guide-output">${escape(to)}</span></div><div class="guide-device-label">On your computer</div></div>`;

const card = (post, level = 2) => `<li class="post-card" data-category="${slug(post.category)}" data-text="${escape([post.heading, post.summary, post.category, ...post.tags].join(" ").toLowerCase())}">
              <p class="post-meta"><span>${escape(post.category)}</span><time datetime="${post.published}">${day(post.published)}</time><span>${post.minutes} min read</span></p>
              <h${level}><a href="/blog/${post.slug}">${escape(post.heading)}</a></h${level}>
              <p>${escape(post.summary)}</p>
            </li>`;

function renderPost(post, posts, shell) {
  const { html, headings } = renderBody(post.body);
  const related = post.related.map((s) => posts.find((p) => p.slug === s));
  return `${head(post.title, post.description)}
  <body>
${rooted(shell.header).replace('<a href="/blog"', '<a href="/blog" aria-current="page"')}
    <main id="main" class="editorial-page article-page">
      <section class="page-hero illustrated-hero article-hero" aria-labelledby="page-title">
        <div class="wrap-wide">
          <nav class="breadcrumb" aria-label="Breadcrumb"><a href="/">Filewirl</a> / <a href="/blog">Blog</a> / <span aria-current="page">${escape(post.heading)}</span></nav>
          <h1 id="page-title">${escape(post.heading)}</h1>
          <p class="lede">${escape(post.summary)}</p>
          <p class="post-meta"><span>By <a href="/about#creator" rel="author">Rohit Kumar Pulamarasetty</a></span><span>Published <time datetime="${post.published}">${day(post.published)}</time></span>${post.updated !== post.published ? `<span>Updated <time datetime="${post.updated}">${day(post.updated)}</time></span>` : ""}<span>${post.minutes} min read</span></p>
          ${files(...post.files.split(",").map((f) => f.trim()))}
        </div>
      </section>
      <div class="wrap-wide editorial-layout">
        <nav class="article-index" aria-label="On this page">
          <h2>On this page</h2>
          <ul>${headings.map(([id, text]) => `<li><a href="#${id}">${escape(text)}</a></li>`).join("")}</ul>
          <div class="article-shortcuts"><a href="/blog">All articles</a><a href="/download">Get Filewirl</a></div>
        </nav>
        <article class="article-body" aria-labelledby="page-title">
          ${html}
          <p class="post-tags"><a href="/blog#${slug(post.category)}">${escape(post.category)}</a>${post.tags.map((t) => `<span>${escape(t)}</span>`).join("")}</p>
        </article>
      </div>
      <section class="section" aria-labelledby="related-title">
        <div class="wrap-wide">
          <div class="section-head"><h2 id="related-title">Read next</h2></div>
          <ul class="post-list">
            ${related.map((p) => card(p, 3)).join("\n            ")}
          </ul>
        </div>
      </section>
      ${closing}
    </main>
${rooted(shell.footer)}
  </body>
</html>
`;
}

function renderIndex(posts, shell) {
  const used = CATEGORIES.filter((c) => posts.some((p) => p.category === c));
  return `${head("Filewirl Blog: file formats, privacy and offline tools", "Practical guides to converting, compressing and cleaning files on your own computer, and plain explanations of formats, metadata and image size.", '\n    <script src="/blog.js" defer></script>')}
  <body>
${rooted(shell.header).replace('<a href="/blog"', '<a href="/blog" aria-current="page"')}
    <main id="main" class="editorial-page blog-page">
      <section class="page-hero illustrated-hero" aria-labelledby="page-title">
        <div class="wrap-wide">
          <nav class="breadcrumb" aria-label="Breadcrumb"><a href="/">Filewirl</a> / <span aria-current="page">Blog</span></nav>
          <h1 id="page-title">Working with files, explained.</h1>
          <p class="lede">Guides to everyday file jobs and the formats behind them. Most of the advice works with any program, not only Filewirl.</p>
          ${files("PDF", "JPG")}
        </div>
      </section>
      <section class="section" aria-label="Articles">
        <div class="wrap-wide">
          <div class="directory-bar post-tools" data-post-tools hidden>
            <label class="search-label"><svg viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="10" cy="10" r="6" /><path d="m15 15 5 5" /></svg><input id="post-search" type="search" aria-label="Search articles" placeholder="Search articles…" autocomplete="off" /></label>
            <div class="format-browser" role="group" aria-label="Categories"><button type="button" class="format-choice" data-category="all" aria-pressed="true">All</button>${used.map((c) => `<button type="button" class="format-choice" id="${slug(c)}" data-category="${slug(c)}" aria-pressed="false">${escape(c)}</button>`).join("")}</div>
          </div>
          <p id="post-count" role="status"></p>
          <ul class="post-list" id="posts">
            ${posts.map((p) => card(p)).join("\n            ")}
          </ul>
          <p id="no-posts" hidden>No article matches. Try another word, or look in the <a href="/features">tool directory</a>.</p>
          <p class="post-feed"><a href="/feed.xml">RSS feed</a></p>
        </div>
      </section>
      ${closing}
    </main>
${rooted(shell.footer)}
  </body>
</html>
`;
}

export async function writeBlog(source, output, origin) {
  const posts = await readPosts(source);
  const shell = await readShell(source);
  await mkdir(resolve(output, "blog"), { recursive: true });
  await writeFile(resolve(output, "blog.html"), renderIndex(posts, shell));
  for (const post of posts) await writeFile(resolve(output, `blog/${post.slug}.html`), renderPost(post, posts, shell));
  const latest = posts.map((p) => p.updated).sort().at(-1);
  const rfc = (iso) => new Date(`${iso}T00:00:00Z`).toUTCString();
  await writeFile(resolve(output, "feed.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom"><channel>
<title>Filewirl Blog</title><link>${origin}/blog</link><description>Guides to everyday file jobs and the formats behind them.</description><language>en</language><lastBuildDate>${rfc(latest)}</lastBuildDate>
<atom:link href="${origin}/feed.xml" rel="self" type="application/rss+xml"/>
${posts.map((p) => `<item><title>${escape(p.heading)}</title><link>${origin}/blog/${p.slug}</link><guid>${origin}/blog/${p.slug}</guid><pubDate>${rfc(p.published)}</pubDate><category>${escape(p.category)}</category><description>${escape(p.summary)}</description></item>`).join("\n")}
</channel></rss>
`);
  const notes = resolve(output, "llms.txt");
  const links = [`- [Blog](${origin}/blog): Guides to everyday file jobs and the formats behind them.`, ...posts.map((p) => `- [${p.heading}](${origin}/blog/${p.slug}): ${p.summary}`)].join("\n");
  await writeFile(notes, (await readFile(notes, "utf8")).replace(/(<!-- blog:start -->)[\s\S]*?(<!-- blog:end -->)/, (_, start, end) => `${start}\n${links}\n${end}`));
  return posts;
}
