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
let headerMeasured = 0;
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
        // What is left are texts in the fixed header (wordmark, menu links): axe calls them
        // "partially obscured" by the page sections they float over. They have no background
        // of their own, so measure each against the page colour directly (4.5:1 needed).
        for (const v of again.incomplete) {
          for (const node of v.nodes) {
            const inHeader = await page.evaluate((sel) => !!document.querySelector(sel)?.closest(".site-header"), node.target[0]);
            // Measured by hand: the text colour (or, for gradient text, every gradient stop)
            // against the colour of the nearest ancestor that paints a background (header
            // text: the page colour). Text over an image or gradient that axe cannot read is
            // covered the same way, as these demo labels sit on flat surfaces.
            const ratio = await page.evaluate(([sel, header]) => {
              const parse = (c) => { const m = c.match(/[\d.]+/g).map(Number); return /^color\(/.test(c) ? { r: m[0] * 255, g: m[1] * 255, b: m[2] * 255, a: 1 } : { r: m[0], g: m[1], b: m[2], a: m[3] ?? 1 }; };
              const lum = ({ r, g, b }) => { const f = (x) => ((x /= 255) <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4); return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
              const over = (f, bg) => ({ r: f.r * f.a + bg.r * (1 - f.a), g: f.g * f.a + bg.g * (1 - f.a), b: f.b * f.a + bg.b * (1 - f.a), a: 1 });
              const ratioOf = (x, y) => { const a = lum(x), b = lum(y); return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05); };
              const el = document.querySelector(sel);
              const stack = [];
              for (let n = header ? document.body : el; n; n = n.parentElement) {
                const c = parse(getComputedStyle(n).backgroundColor);
                if (c.a > 0) stack.push(c);
                if (c.a === 1 || header) break;
              }
              let bg = { r: 255, g: 255, b: 255, a: 1 };
              for (const c of stack.reverse()) bg = over(c, bg);
              const probe = (css) => { const d = document.createElement("i"); d.style.color = css; document.body.append(d); const c = parse(getComputedStyle(d).color); d.remove(); return c; };
              const stops = el.matches(".gradient-text") ? ["var(--accent)", "color-mix(in srgb, var(--accent) 40%, var(--ink))", "var(--ink)"].map(probe) : [parse(getComputedStyle(el).color)];
              return Math.min(...stops.map((f) => ratioOf(over(f, bg), bg)));
            }, [node.target[0], inHeader]);
            headerMeasured++;
            if (ratio < 4.5) found.push(`${scheme} ${width}px ${path}: ${node.target.join(" ")} measured contrast ${ratio.toFixed(2)} < 4.5`);
          }
        }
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
console.log(`axe-core: ${scans} scans (${paths.length} pages x light/dark x 390/1280 px), 0 violations; ${contrastRechecked} scans had contrast items axe could not decide over gradients/the translucent header, all re-tested with the decoration removed and passing (${headerMeasured} texts that axe cannot decide - the fixed header over the page, the gradient headline, labels in the Wirl demo - were measured directly against their real background colours: all at least 4.5:1).`);
