// Draws the 1200x630 link previews for /wirl, /studio, /blog and each article
// into assets/social/. Run it after adding or renaming an article, and commit
// the pictures. The other pages share assets/og-image.jpg.
//   node website/scripts/social-cards.mjs [slug ...]
import { mkdir, readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { readPosts } from "./blog.mjs";
import { escape } from "./guides.mjs";

const web = resolve(import.meta.dirname, "..");
const data = async (file, type) => `data:${type};base64,${(await readFile(resolve(web, file))).toString("base64")}`;
const font = await data("assets/fonts/mona-sans.woff2", "font/woff2");
const logo = await data("assets/filewirl-192.png", "image/png");
const wheel = await data("assets/shots/wirl-light.webp", "image/webp");
const shot = (name) => data(`assets/shots/${name}-light-960.webp`, "image/webp");
const cards = [
  { slug: "wirl", label: "Quick file actions", text: "File actions, right where your files are.", picture: wheel, round: true },
  { slug: "studio", label: "The full workspace", text: "Every file tool in one window.", picture: await shot("studio-editor") },
  { slug: "blog", label: "Blog", text: "Working with files, explained.", picture: await shot("studio-home") },
  ...(await readPosts(web)).map((p) => ({ slug: p.slug, label: p.category, text: p.heading })),
];
const only = process.argv.slice(2);
await mkdir(resolve(web, "assets/social"), { recursive: true });
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
for (const card of cards.filter((c) => !only.length || only.includes(c.slug))) {
  await page.setContent(`<style>
@font-face{font-family:Mona;src:url(${font});font-weight:200 900}
*{box-sizing:border-box;margin:0}body{width:1200px;height:630px;overflow:hidden;font-family:Mona,sans-serif;color:#0f1433;
background:radial-gradient(ellipse 60% 90% at 100% 0,#c9c2ff,transparent 70%),radial-gradient(ellipse 55% 80% at 0 110%,#bcdcff,transparent 70%),#f7f8fd;padding:64px 72px;display:flex;flex-direction:column;position:relative}
.brand{display:flex;align-items:center;gap:16px;font-size:40px;font-weight:750}.brand img{width:64px;height:64px;border-radius:14px}
.label{margin-top:auto;font-size:26px;font-weight:650;color:#3d4bd1}
h1{margin-top:14px;font-size:${card.text.length > 52 ? 62 : 72}px;line-height:1.08;font-weight:780;max-width:${card.picture ? 540 : 1000}px;text-wrap:balance}
.foot{margin-top:auto;font-size:25px;font-weight:550;color:#4a5170}
.art{position:absolute;right:${card.round ? 64 : -150}px;top:${card.round ? 95 : 140}px;width:${card.round ? 440 : 700}px;${card.round ? "border-radius:50%;" : "border-radius:18px;box-shadow:0 24px 70px #2b2f7a40;"}}
</style><div class="brand"><img src="${logo}">filewirl</div><p class="label">${escape(card.label)}</p><h1>${escape(card.text)}</h1><p class="foot">Free, offline and open source</p>${card.picture ? `<img class="art" src="${card.picture}">` : ""}`);
  await page.evaluate(() => Promise.all([document.fonts.load("700 40px Mona"), ...[...document.images].map((i) => i.decode())]));
  await page.screenshot({ path: resolve(web, `assets/social/${card.slug}.jpg`), type: "jpeg", quality: 86 });
}
await browser.close();
