// Capture the actual static build (not a reconstructed mock) for visual review.
// Usage: node website/scripts/review-screenshots.mjs /path/to/checkout /output
import { execFileSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, rm } from "node:fs/promises";
import { resolve, join } from "node:path";
import { tmpdir } from "node:os";
import { chromium, firefox, webkit } from "playwright";
import assert from "node:assert/strict";
import { serveBuild } from "./site-server.mjs";

const web = resolve(process.argv[2] ?? resolve(import.meta.dirname, "../.."), "website");
const out = resolve(process.argv[3] ?? "website-review-shots");
const temp = await mkdtemp(join(tmpdir(), "filewirl-review-"));
const dist = join(temp, "site");
let site, browser;
try {
  execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "" } });
  site = await serveBuild(dist, web);
  const engine = process.env.BROWSER || "chromium";
  browser = await ({ chromium, firefox, webkit })[engine].launch();
  const sitemap = await readFile(join(dist, "sitemap.xml"), "utf8");
  const allPaths = [...sitemap.matchAll(/<loc>https?:\/\/[^/]+(\/[^<]*)<\/loc>/g)].map((m) => m[1]);
  const paths = process.env.ROUTES ? process.env.ROUTES.split(",") : [...allPaths, "/this-page-does-not-exist"];
  await mkdir(out, { recursive: true });
  for (const theme of (process.env.THEMES || "light,dark").split(",")) for (const width of (process.env.WIDTHS || "390,768,1024,1440,1920").split(",").map(Number)) {
    const context = await browser.newContext({ colorScheme: theme, reducedMotion: "reduce", viewport: { width, height: 900 } });
    const page = await context.newPage();
    for (const path of paths) {
      await page.goto(site.base + path, { waitUntil: "load" });
      await page.evaluate(() => document.fonts.ready);
      const layout = await page.evaluate(() => ({
        headings: document.querySelectorAll("main h1").length,
        width: document.documentElement.scrollWidth,
        font: [...document.fonts].some(f => f.family.includes("Mona Sans") && !f.family.includes("Fallback") && f.status === "loaded"),
        theme: document.documentElement.dataset.theme,
      }));
      assert.equal(layout.headings, 1, path + " h1");
      assert(layout.width <= width + 1, `${engine} ${theme} ${width} ${path} overflow: ${layout.width}`);
      assert(layout.font, path + " Mona Sans loaded on navigation");
      assert.equal(layout.theme, theme, path + " theme");
      await page.evaluate(() => document.fonts.ready);
      await page.evaluate(() => { for (const img of document.images) img.loading = "eager"; });
      await page.evaluate(() => Promise.all([...document.images].map((img) => img.decode().catch(() => {}))));
      const broken = await page.evaluate(() => [...document.images].filter(img => img.getAttribute("src") && !img.closest("[hidden]") && getComputedStyle(img).display !== "none" && !img.naturalWidth).map(img => img.src));
      assert.deepEqual(broken, [], path + " missing images");
      if (process.env.NO_SHOTS !== "1") await page.screenshot({ path: join(out, `${theme}-${width}-${path.slice(1) || "home"}.png`), fullPage: process.env.VIEWPORT_ONLY !== "1", animations: "disabled" });
      console.log(`PASS ${engine} ${theme} ${width} ${path}`);
    }
    await context.close();
  }
} finally {
  await browser?.close();
  site?.close?.();
  await rm(temp, { recursive: true, force: true });
}
