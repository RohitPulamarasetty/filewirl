// Lighthouse (mobile and desktop) for every page of the built site, served
// with Brotli and the production headers. Lighthouse is not a dependency of
// this package; it runs through npx at the pinned version.
//   node scripts/lighthouse-audit.mjs [path ...]     (default: every page)
// Needs a Chrome: set CHROME_PATH or let Playwright's Chromium be used.
// Writes lighthouse.json to $AUDIT_OUT (or the temp directory) and exits 1
// when any category is below 100.
import { execFile, execFileSync } from "node:child_process";
import { promisify } from "node:util";
const execFileAsync = promisify(execFile); // the server lives in this process, so never block the event loop
import { mkdtemp, readFile, rm, writeFile, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium } from "playwright";
import { serveBuild } from "./site-server.mjs";

const web = resolve(import.meta.dirname, "..");
const temp = await mkdtemp(join(tmpdir(), "filewirl-lh-"));
const out = process.env.AUDIT_OUT ? resolve(process.env.AUDIT_OUT) : temp;
await mkdir(out, { recursive: true });
const dist = join(temp, "site");
execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "" }, stdio: "pipe" });
const sitemap = await readFile(join(dist, "sitemap.xml"), "utf8");
const paths = process.argv.slice(2).length ? process.argv.slice(2) : [...sitemap.matchAll(/<loc>https?:\/\/[^/]+(\/[^<]*)<\/loc>/g)].map((m) => m[1]);
if (!process.argv.slice(2).length) paths.push("/this-page-does-not-exist");
const site = await serveBuild(dist, web);
const chrome = process.env.CHROME_PATH || chromium.executablePath();
const rows = [];
for (const path of paths) {
  for (const mode of ["mobile", "desktop"]) {
    const args = ["--yes", "lighthouse@13.8.0", site.base + path, "--output=json", "--quiet", '--chrome-flags=--headless=new --no-sandbox', "--only-categories=performance,accessibility,best-practices,seo"];
    if (mode === "desktop") args.push("--preset=desktop");
    if (path === "/this-page-does-not-exist") args.push("--ignore-status-code"); // Lighthouse refuses non-2xx pages by default; the 404 page is a page too
    const run = await execFileAsync("npx", args, { encoding: "utf8", maxBuffer: 1 << 28, timeout: 240000, env: { ...process.env, CHROME_PATH: chrome } }).catch((e) => ({ stdout: "", stderr: String(e.stderr || e.message) }));
    let lhr;
    try {
      lhr = JSON.parse(run.stdout);
    } catch {
      rows.push({ path, mode, error: (run.stderr || "no output").slice(0, 300) });
      continue;
    }
    const score = (k) => Math.round((lhr.categories[k].score ?? 0) * 100);
    const failing = Object.values(lhr.audits).filter((a) => a.score !== null && a.score < 1 && a.scoreDisplayMode !== "informative" && a.scoreDisplayMode !== "manual" && a.scoreDisplayMode !== "notApplicable").map((a) => `${a.id}=${a.score}`);
    rows.push({
      path, mode,
      performance: score("performance"), accessibility: score("accessibility"), bestPractices: score("best-practices"), seo: score("seo"),
      lcp: lhr.audits["largest-contentful-paint"].displayValue, cls: lhr.audits["cumulative-layout-shift"].displayValue, tbt: lhr.audits["total-blocking-time"].displayValue,
      failing,
    });
    console.log(JSON.stringify(rows.at(-1)));
  }
}
await writeFile(join(out, "lighthouse.json"), JSON.stringify(rows, null, 2));
site.close();
if (!process.env.AUDIT_OUT) await rm(temp, { recursive: true, force: true });
const below = rows.filter((r) => r.error || [r.performance, r.accessibility, r.bestPractices, r.seo].some((s) => s < 100));
console.log(`${rows.length} runs, ${below.length} below 100 or failed.`);
process.exitCode = below.length ? 1 : 0;
