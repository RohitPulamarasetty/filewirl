// Capture the actual static build (not a reconstructed mock) for visual review.
// Usage: node website/scripts/review-screenshots.mjs /path/to/checkout /output
import { execFileSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, rm } from "node:fs/promises";
import { resolve, join } from "node:path";
import { tmpdir } from "node:os";
import { chromium } from "playwright";
import { serveBuild } from "./site-server.mjs";

const web = resolve(process.argv[2] ?? resolve(import.meta.dirname, "../.."), "website");
const out = resolve(process.argv[3] ?? "website-review-shots");
const temp = await mkdtemp(join(tmpdir(), "filewirl-review-"));
const dist = join(temp, "site");
let site, browser;
try {
  execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "" } });
  site = await serveBuild(dist, web);
  browser = await chromium.launch();
  const sitemap = await readFile(join(dist, "sitemap.xml"), "utf8");
  const paths = [...sitemap.matchAll(/<loc>https?:\/\/[^/]+(\/[^<]*)<\/loc>/g)].map((m) => m[1]);
  await mkdir(out, { recursive: true });
  for (const theme of (process.env.THEMES || "light,dark").split(",")) for (const width of (process.env.WIDTHS || "390,768,1024,1440,1920").split(",").map(Number)) {
    const context = await browser.newContext({ colorScheme: theme, reducedMotion: "reduce", viewport: { width, height: 900 } });
    const page = await context.newPage();
    for (const path of [...paths, "/this-page-does-not-exist"]) {
      await page.goto(site.base + path, { waitUntil: "networkidle" });
      await page.evaluate(() => document.fonts.ready);
      await page.evaluate(() => { for (const img of document.images) img.loading = "eager"; });
      await page.evaluate(() => Promise.all([...document.images].map((img) => img.decode().catch(() => {}))));
      await page.screenshot({ path: join(out, `${theme}-${width}-${path.slice(1) || "home"}.png`), fullPage: true, animations: "disabled" });
    }
    await context.close();
  }
} finally {
  await browser?.close();
  site?.close?.();
  await rm(temp, { recursive: true, force: true });
}
