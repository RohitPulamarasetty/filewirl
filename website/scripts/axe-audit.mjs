// axe-core on every page of the built site (and the 404 page), in light and
// dark appearance at a phone and a desktop width, WCAG 2.0/2.1/2.2 A and AA
// plus axe's best-practice rules. Chromium. Exits 1 on any violation.
//   node scripts/axe-audit.mjs
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium } from "playwright";
import { AxeBuilder } from "@axe-core/playwright";
import { serveBuild } from "./site-server.mjs";

const web = resolve(import.meta.dirname, "..");
const temp = await mkdtemp(join(tmpdir(), "filewirl-axe-"));
const dist = join(temp, "site");
execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "" }, stdio: "pipe" });
const sitemap = await readFile(join(dist, "sitemap.xml"), "utf8");
const paths = [...sitemap.matchAll(/<loc>https?:\/\/[^/]+(\/[^<]*)<\/loc>/g)].map((m) => m[1]);
paths.push("/this-page-does-not-exist");
const site = await serveBuild(dist, web);
const browser = await chromium.launch();
const found = [];
let scans = 0;
let contrastRechecked = 0;
for (const scheme of ["light", "dark"]) {
  for (const width of [390, 1280]) {
    const context = await browser.newContext({ viewport: { width, height: 900 }, colorScheme: scheme });
    for (const path of paths) {
      const page = await context.newPage();
      await page.goto(site.base + path, { waitUntil: "networkidle" });
      await page.addStyleTag({ content: "html{scroll-behavior:auto!important}" }); // smooth scrolling would leave the page mid-flight
      const height = await page.evaluate(() => document.documentElement.scrollHeight);
      for (let y = 0; y < height; y += 600) await page.evaluate((t) => scrollTo(0, t), y);
      await page.evaluate(() => scrollTo(0, 0));
      await page.waitForTimeout(500);
      const result = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"]).analyze();
      scans++;
      for (const v of result.violations) found.push(`${scheme} ${width}px ${path}: ${v.id} (${v.impact}) x${v.nodes.length}: ${v.nodes[0].target.join(" ")} ${v.nodes[0].failureSummary?.split("\n")[1] || ""}`);
      // axe cannot compute contrast over gradient pseudo-elements or the translucent
      // blurred header. Re-test those elements with the decoration removed so the
      // text is measured against the real page colours; anything still open is reported.
      if (result.incomplete.some((i) => i.id === "color-contrast")) {
        await page.addStyleTag({ content: "*::before,*::after{background:none!important;background-image:none!important;box-shadow:none!important}.site-header{background:none!important;backdrop-filter:none!important}" });
        const again = await new AxeBuilder({ page }).withRules(["color-contrast"]).analyze();
        for (const v of again.violations) found.push(`${scheme} ${width}px ${path}: color-contrast without decoration x${v.nodes.length}: ${v.nodes[0].target.join(" ")} ${v.nodes[0].failureSummary?.split("\n")[1] || ""}`);
        for (const v of again.incomplete) found.push(`${scheme} ${width}px ${path}: color-contrast still undecidable x${v.nodes.length}: ${v.nodes[0].target.join(" ")} ${v.nodes[0].any[0]?.message || ""}`);
        contrastRechecked++;
      }
      await page.close();
    }
    await context.close();
  }
}
await browser.close();
site.close();
await rm(temp, { recursive: true, force: true });
if (found.length) {
  console.error(found.join("\n"));
  console.error(`\n${found.length} findings in ${scans} scans.`);
  process.exit(1);
}
console.log(`axe-core: ${scans} scans (${paths.length} pages x light/dark x 390/1280 px), 0 violations; ${contrastRechecked} scans had contrast items axe could not decide over gradients/the translucent header, all re-tested with the decoration removed and passing.`);
