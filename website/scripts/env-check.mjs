// Build-time configuration: SITE_URL, GOOGLE_SITE_VERIFICATION and
// GA_MEASUREMENT_ID configured, missing and invalid. Each case runs the real
// prepare-site.mjs into a fresh directory and reads what it wrote.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
const web = resolve(import.meta.dirname, "..");
const config = JSON.parse(readFileSync(join(web, "site-config.json"), "utf8"));
const root = mkdtempSync(join(tmpdir(), "fw-env-"));
const clean = Object.fromEntries(Object.entries(process.env).filter(([k]) => !["SITE_URL", "GA_MEASUREMENT_ID", "GOOGLE_SITE_VERIFICATION", "VERCEL_ENV"].includes(k)));
let n = 0;
function build(env) {
  const dist = join(root, String(n++));
  try {
    execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...clean, ...env }, stdio: "pipe" });
    return { dist };
  } catch (e) {
    return { error: String(e.stderr) };
  }
}
const read = (d, f) => readFileSync(join(d, f), "utf8");
const pages = (d) => readdirSync(d).filter((f) => f.endsWith(".html"));
const token = "abcDEF0123456789_-abcDEF0123456789";

// Missing: falls back to site-config.json, no analytics, no verification tag.
{
  const { dist, error } = build({ VERCEL_ENV: "production" });
  assert.ok(dist, error);
  assert.ok(read(dist, "robots.txt").includes(`Sitemap: ${config.origin}/sitemap.xml`), "robots sitemap line");
  assert.ok(read(dist, "index.html").includes(`<link rel="canonical" href="${config.origin}/"`), "canonical");
  assert.ok(!/google-site-verification|ga-measurement-id/.test(read(dist, "index.html")), "no tags when unset");
}
// Configured: every page, sitemap, robots, llms.txt and structured data follow SITE_URL.
{
  const { dist, error } = build({ VERCEL_ENV: "production", SITE_URL: "https://filewirl.app", GOOGLE_SITE_VERIFICATION: token, GA_MEASUREMENT_ID: "G-ABC123DEF4" });
  assert.ok(dist, error);
  for (const page of pages(dist)) {
    const html = read(dist, page);
    if (page === "404.html") continue;
    assert.ok(!html.includes(config.origin) || config.origin === "https://filewirl.app", `${page} still names ${config.origin}`);
    assert.ok(html.includes('<link rel="canonical" href="https://filewirl.app/'), `${page} canonical`);
  }
  for (const f of ["sitemap.xml", "robots.txt", "llms.txt"]) assert.ok(!read(dist, f).includes(config.origin) || config.origin === "https://filewirl.app", `${f} still names ${config.origin}`);
  assert.ok(read(dist, "index.html").includes(`<meta name="google-site-verification" content="${token}"`), "verification tag");
  assert.ok(/<meta name="ga-measurement-id" content="G-ABC123DEF4"/.test(read(dist, "index.html")), "GA id meta tag written");
}
// Invalid values stop the build with a message naming the variable.
for (const [env, name] of [
  [{ SITE_URL: "http://filewirl.app" }, "SITE_URL"],
  [{ SITE_URL: "not a url" }, "SITE_URL"],
  [{ GA_MEASUREMENT_ID: "UA-12345-1" }, "GA_MEASUREMENT_ID"],
  [{ GA_MEASUREMENT_ID: "G-" }, "GA_MEASUREMENT_ID"],
  [{ GOOGLE_SITE_VERIFICATION: '"><script>alert(1)</script>' }, "GOOGLE_SITE_VERIFICATION"],
  [{ GOOGLE_SITE_VERIFICATION: "short" }, "GOOGLE_SITE_VERIFICATION"],
]) {
  const { dist, error } = build({ VERCEL_ENV: "production", ...env });
  assert.equal(dist, undefined, `${JSON.stringify(env)} should fail the build`);
  assert.ok(error.includes(name) || /Invalid URL|ERR_INVALID_URL/.test(error), `${JSON.stringify(env)}: ${error.slice(0, 200)}`);
}
// Preview builds never carry analytics or the production verification tag.
{
  const { dist, error } = build({ VERCEL_ENV: "preview", GA_MEASUREMENT_ID: "G-ABC123DEF4", GOOGLE_SITE_VERIFICATION: token });
  assert.ok(dist, error);
  assert.ok(!/google-site-verification/.test(read(dist, "index.html")), "no verification tag in preview");
  assert.ok(!read(dist, "index.html").includes("G-ABC123DEF4"), "no GA id in preview");
}
rmSync(root, { recursive: true, force: true });
console.log(`environment configuration: ${n} builds checked`);
