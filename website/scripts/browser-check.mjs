import assert from "node:assert/strict";
import { readPosts } from "./blog.mjs";
import { createServer } from "node:http";
import { readFile, stat, mkdir } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { createHash } from "node:crypto";
import { chromium } from "playwright";
import { AxeBuilder } from "@axe-core/playwright";

const web = resolve(import.meta.dirname, "..");
const types = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".webp": "image/webp",
  ".woff2": "font/woff2",
  ".ico": "image/x-icon",
  ".webmanifest": "application/manifest+json",
};
const server = createServer(async (req, res) => {
  try {
    const pathname = decodeURIComponent(
      new URL(req.url, "http://localhost").pathname,
    );
    // Mirror Vercel's cleanUrls: *.html redirects permanently, clean paths serve the page.
    if (/\.html$/.test(pathname)) {
      const clean = pathname === "/index.html" ? "/" : pathname.slice(0, -5);
      res.writeHead(308, { Location: clean + new URL(req.url, "http://localhost").search });
      return res.end();
    }
    const file = resolve(
      web,
      "." + (pathname === "/" ? "/index.html" : extname(pathname) ? pathname : `${pathname}.html`),
    );
    if (
      !file.startsWith(web + sep) ||
      !types[extname(file)] ||
      !(await stat(file)).isFile()
    )
      throw Error("Not found");
    res.writeHead(200, {
      "Content-Type": types[extname(file)],
      "Cache-Control": "no-store",
    });
    res.end(await readFile(file));
  } catch {
    res.writeHead(404);
    res.end("Not found");
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const captures = process.env.FILEWIRL_CAPTURE_DIR;
if (captures) await mkdir(captures, { recursive: true });
async function capture(page, name) {
  if (captures)
    await page.screenshot({ path: resolve(captures, name + ".png") });
}
let browser;
const errors = [];
const checks = [];
const ready = async (page) => {
  await page.waitForLoadState("networkidle");
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all(
      [...document.images]
        .filter((i) => i.getAttribute("src") && i.loading!=="lazy")
        .map((i) => i.decode()),
    );
  });
};
// The whole check is long. FILEWIRL_SITE_PART=light, dark or behaviour runs one
// part, so the three can run side by side; without it everything runs.
const part = process.env.FILEWIRL_SITE_PART;
assert(!part || ["light", "dark", "behaviour"].includes(part), `Unknown part: ${part}`);
const themes = part === "behaviour" ? [] : part ? [part] : ["light", "dark"];
try { parts: {
  browser = await chromium.launch({
    headless: true,
    ...(process.env.FILEWIRL_CHROMIUM
      ? { executablePath: process.env.FILEWIRL_CHROMIUM }
      : {}),
  });
  for (const theme of themes)
    for (const [width, height] of [
      [1680, 1000],
      [1280, 900],
      [768, 1024],
      [375, 812],
      [320, 740],
      [2560, 1440],
    ]) {
      const context = await browser.newContext({
        viewport: { width, height },
        colorScheme: theme,
        reducedMotion: "reduce",
      });
      const page = await context.newPage();
      page.on("pageerror", (error) => errors.push(error.message));
      page.on("console", (message) => message.type() === "error" && errors.push(`console: ${message.text()}`));
      page.on("requestfailed", (request) => errors.push(`failed request: ${request.url()}`));
      for (const document of ["index.html", "features.html", "download.html", "about.html", "merge-pdf.html", "video-converter.html"]) {
        await page.goto(`${base}${document === "index.html" ? "/" : "/" + document.replace(".html", "")}`);
        await ready(page);
        assert.equal(
          await page.locator("html").getAttribute("data-theme"),
          theme,
        );
        assert.equal(
          await page.evaluate(
            () => document.documentElement.scrollWidth > innerWidth,
          ),
          false,
          `${document} overflows at ${width}px`,
        );
        await capture(page, `${theme}-${width}-${document}`);
        if(document==='index.html'){
          assert(await page.locator(".local-table thead th:nth-child(2)").evaluate(e => getComputedStyle(e).backgroundColor === "rgba(0, 0, 0, 0)" && getComputedStyle(e).boxShadow === "none"), "Comparison heading stays neutral");
          const image=page.locator('.screen img').filter({visible:true}).first();
          await image.scrollIntoViewIfNeeded();
          await image.evaluate(el=>el.decode());
          assert((await image.evaluate(el=>el.currentSrc)).includes(`studio-home-${theme}`), 'Screenshot must match the active appearance');
          assert(await image.evaluate(el=>el.complete && el.naturalWidth>=250));
          assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
        }
        const audit = await new AxeBuilder({ page })
          .withTags(["wcag2a", "wcag2aa", "wcag21aa"])
          .analyze();
        assert.deepEqual(
          audit.violations.map((v) => ({
            id: v.id,
            targets: v.nodes.map((n) => n.target),
          })),
          [],
          `${theme} ${document} accessibility at ${width}px`,
        );
      }
      await context.close();
      checks.push(`${theme}: both pages at ${width}px`);
    }
  // Documentation and comparison pages on a small phone, a tablet and a laptop.
  const contentSlugs = JSON.parse(await readFile(resolve(web, "pages.json"), "utf8")).pages.map((g) => g.slug).concat((await readPosts(web)).map((p) => `blog/${p.slug}`));
  for (const theme of themes)
    for (const [width, height] of [[320, 700], [820, 1180], [1024, 768]]) {
      const context = await browser.newContext({ viewport: { width, height }, colorScheme: theme, reducedMotion: "reduce" });
      const page = await context.newPage();
      page.on("pageerror", (error) => errors.push(`${error.message}`));
      page.on("console", (message) => message.type() === "error" && errors.push(`console: ${message.text()}`));
      page.on("requestfailed", (request) => errors.push(`failed request: ${request.url()}`));
      for (const slug of contentSlugs) {
        const response = await page.goto(`${base}/${slug}`);
        assert.equal(response.status(), 200, slug);
        await ready(page);
        assert.equal(await page.locator("h1").count(), 1, `${slug}: one h1`);
        const jumpLinks = page.locator('.article-index a[href^="#"]');
        assert(await jumpLinks.count() >= 2, `${slug}: section navigation present`);
        for (const href of await jumpLinks.evaluateAll((links) => links.map((a) => a.getAttribute("href")))) {
          assert.equal(await page.locator(href).count(), 1, `${slug}: ${href} resolves`);
        }
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false, `${slug} overflows at ${width}px`);
        const audit = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
        assert.deepEqual(audit.violations.map((v) => ({ id: v.id, targets: v.nodes.map((n) => n.target) })), [], `${theme} ${slug} accessibility at ${width}px`);
      }
      await context.close();
      checks.push(`${theme}: ${contentSlugs.length} content pages at ${width}px accessible without overflow`);
    }
  // Every task page, in both appearances on a phone and a desktop: no console
  // errors or failed requests, no horizontal overflow, no axe violations, one
  // h1, structured data that parses, and a working question disclosure.
  const guideSlugs = JSON.parse(await readFile(resolve(web, "guides.json"), "utf8")).guides.map((g) => g.slug);
  for (const theme of themes)
    for (const [width, height] of [[375, 812], [1280, 900]]) {
      const context = await browser.newContext({ viewport: { width, height }, colorScheme: theme, reducedMotion: "reduce" });
      const page = await context.newPage();
      page.on("pageerror", (error) => errors.push(`${error.message}`));
      page.on("console", (message) => message.type() === "error" && errors.push(`console: ${message.text()}`));
      page.on("requestfailed", (request) => errors.push(`failed request: ${request.url()}`));
      for (const slug of guideSlugs) {
        const response = await page.goto(`${base}/${slug}`);
        assert.equal(response.status(), 200, slug);
        await ready(page);
        assert.equal(await page.locator("h1").count(), 1, `${slug}: one h1`);
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false, `${slug} overflows at ${width}px`);
        const data = await page.evaluate(() => [...document.querySelectorAll('script[type="application/ld+json"]')].map((n) => JSON.parse(n.textContent)["@graph"].map((x) => x["@type"])));
        assert.equal(data.length, 1);
        assert(data[0].includes("FAQPage") && data[0].includes("HowTo") && data[0].includes("BreadcrumbList"), `${slug}: structured data`);
        const audit = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
        assert.deepEqual(audit.violations.map((v) => ({ id: v.id, targets: v.nodes.map((n) => n.target) })), [], `${theme} ${slug} accessibility at ${width}px`);
      }
      // Question disclosure opens from the keyboard.
      await page.goto(`${base}/${guideSlugs[0]}`);
      const summary = page.locator(".faq-list summary").first();
      await summary.focus();
      await page.keyboard.press("Enter");
      assert.equal(await page.locator(".faq-list details").first().evaluate((d) => d.open), true);
      await context.close();
      checks.push(`${theme}: ${guideSlugs.length} task pages at ${width}px, no console errors, no overflow, accessible, structured data`);
    }
  if (themes.length === 1) {
    assert.deepEqual(errors, []);
    console.log(checks.map((s) => `✓ ${s}`).join("\n"));
    break parts;
  }
  const context = await browser.newContext({
    viewport: { width: 1440, height: 1100 },
    colorScheme: "light",
  });
  await context.addInitScript(() => {
    requestAnimationFrame(() => {
      window.__firstRenderedTheme = document.documentElement.dataset.theme;
    });
  });
  const page = await context.newPage();
  page.on("pageerror", (error) => errors.push(error.message));
  const requests = [];
  page.on("request", (r) => requests.push(r.url()));
  await page.goto(base);
  await ready(page);
  assert.equal(
    await page.evaluate(() => FilewirlAppearance.preference()),
    "system",
  );
  assert(await page.evaluate(() => [...document.fonts].some(f => f.family.includes("Mona Sans") && !f.family.includes("Fallback") && f.status === "loaded")), "Original webfont must load on first navigation");
  assert(await page.locator("#hero-title").evaluate(h => h.getBoundingClientRect().height <= parseFloat(getComputedStyle(h).lineHeight) * 2.15), "Desktop hero title must fit two lines");
  assert(await page.locator("#hero-title").evaluate(h => getComputedStyle(h).opacity === "1"), "Hero must be readable during animation");
  assert(await page.locator(".footer-signature span").evaluate(el => !getComputedStyle(el).backgroundImage.includes("url(") && getComputedStyle(el).opacity === "1"), "Footer lettering must not use an image texture");
  assert(await page.locator("#workflow-title").count() === 1, "Wirl and Studio workflow explanation is present");
  const resourceBytes = await page.evaluate(() =>
    performance
      .getEntriesByType("resource")
      .reduce((n, r) => n + r.transferSize, 0),
  );
  assert(
    resourceBytes < 800_000,
    `Initial resource transfer exceeded 800KB: ${resourceBytes}; ${JSON.stringify(await page.evaluate(() => performance.getEntriesByType("resource").filter(r => r.transferSize > 25000).map(r => [new URL(r.name).pathname, r.transferSize])))}`,
  );
  assert(
    requests.every((url) => url.startsWith(base + "/")),
    "Unexpected third-party initial request",
  );
  await page.locator(".theme-toggle").click();
  await page.waitForTimeout(550);
  await page.reload();
  await ready(page);
  assert.equal(
    await page.evaluate(() => window.__firstRenderedTheme),
    "dark",
    "Saved appearance was not applied before the first rendered frame",
  );
  await page
    .getByRole("link", { name: "Features", exact: true })
    .first()
    .click();
  await ready(page);
  assert.equal(
    await page.evaluate(() => FilewirlAppearance.preference()),
    "dark",
  );
  await page.locator(".theme-system").click();
  await page.waitForTimeout(550);
  await page.emulateMedia({ colorScheme: "dark" });
  await page.waitForFunction(
    () => document.documentElement.dataset.theme === "dark",
  );
  await page.emulateMedia({ colorScheme: "light" });
  await page.waitForFunction(
    () => document.documentElement.dataset.theme === "light",
  );
  // A skipped capture must still apply the selected theme without a stuck overlay.
  await page.evaluate(async () => {
    const control = document.querySelector(".theme-toggle");
    await Promise.all([
      FilewirlAppearance.reveal("dark", control),
      FilewirlAppearance.reveal("light", control),
    ]);
  });
  assert.equal(await page.locator("html").getAttribute("data-theme"), "light");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.locator(".theme-toggle").click();
  await page.waitForFunction(
    () => document.documentElement.dataset.theme === "dark",
  );
  assert.equal(await page.locator("html").getAttribute("data-theme"), "dark");
  assert.equal(
    await page.evaluate(
      () =>
        document.getAnimations().filter((a) => a.effect?.pseudoElement).length,
    ),
    0,
  );
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.evaluate(() => {
    document.startViewTransition = undefined;
  });
  await page.locator(".theme-toggle").click();
  await page.waitForFunction(() =>
    document.documentElement.classList.contains("appearance-changing"),
  );
  assert.equal(await page.locator("html").getAttribute("data-theme"), "light");
  await page.waitForFunction(
    () => !document.documentElement.classList.contains("appearance-changing"),
  );
  await page.locator(".theme-system").click();
  await page.waitForTimeout(550);
  await page.locator(".theme-toggle").click();
  await page.waitForFunction(() =>
    document.documentElement.classList.contains("appearance-changing"),
  );
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.evaluate(() =>
    FilewirlAppearance.reveal("light", document.querySelector(".theme-toggle")),
  );
  assert.equal(await page.locator("html").getAttribute("data-theme"), "light");
  assert.equal(
    await page
      .locator("html")
      .evaluate(
        (root) =>
          root.classList.contains("appearance-changing") ||
          root.classList.contains("appearance-capturing"),
      ),
    false,
    "Reduced-motion interruption must clear transition classes",
  );
  await page.locator(".theme-system").click();
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.evaluate(async () => {
    const { revealAppearance } = await import("/appearance-reveal.js");
    const probe = document.createElement("div");
    probe.id = "theme-clock-probe";
    probe.style.cssText = "color:rgb(0,0,0);transition:color 450ms";
    document.body.append(probe);
    getComputedStyle(probe).color;
    await revealAppearance(
      () => {
        probe.style.color = "rgb(255, 255, 255)";
      },
      probe,
      { forceFallback: true },
    );
    getComputedStyle(probe).color;
    probe.getAnimations().forEach((animation) => animation.pause());
  });
  await page.waitForTimeout(550);
  assert.equal(
    await page
      .locator("#theme-clock-probe")
      .evaluate((el) => getComputedStyle(el).color),
    "rgb(255, 255, 255)",
    "A throttled native transition must settle at its deadline",
  );
  await page.locator("#theme-clock-probe").evaluate((el) => el.remove());
  checks.push(
    "Interrupted circular reveal, reduced motion and unsupported-browser fallback",
  );
  checks.push("Saved/system appearance, prepaint persistence and navigation");
  // Only working tools are listed, and there is no availability filter.
  assert.equal(await page.locator("#availability-filter").count(), 0);
  await page.locator("#tool-search").fill("zzzz-no-such-tool");
  assert.equal(await page.locator(".tool-card").count(), 0);
  assert(await page.locator("#empty-search").isVisible());
  assert((await page.locator(".search-suggestions button").count()) >= 2, "An empty search offers places to look");
  // The site finds what the app finds: the same engine, wording and order.
  const firstTool = async (q) => {
    await page.locator("#tool-search").fill(q);
    return page.locator(".tool-card").first().getAttribute("data-tool", { timeout: 5000 });
  };
  for (const [q, id] of [["join two pdf files", "pdf-merge"], ["make image less size", "compress"], ["jpgtopdf", "images-pdf"], ["vidio sound remove", "video-mute"], ["exel to csv", "sheet-convert"], ["recover the split files", "file-join"]]) assert.equal(await firstTool(q), id, q);
  await page.locator("#tool-search").fill("compres pdf");
  assert.deepEqual(await page.locator(".tool-card").first().locator("mark").allTextContents(), ["Compress", "PDF"]);
  await page.locator("#tool-search").fill("make background transparent");
  assert.match(await page.locator(".search-notice").textContent(), /Background removal is planned/);
  // A match in another category is offered, not hidden.
  await page.locator('.format-choice[data-category="audio"]').click();
  await page.locator("#tool-search").fill("merge pdf");
  await page.getByRole("button", { name: "Search all tools" }).click();
  assert.equal(await page.locator(".tool-card").first().getAttribute("data-tool"), "pdf-merge");
  await page.locator("#tool-search").fill("zzzz-no-such-tool");
  assert.notEqual(await page.locator(".directory-bar").evaluate((el) => getComputedStyle(el).position), "sticky", "The search bar is not pinned");
  await page.locator("#clear-filters").click();
  await page.locator('.format-choice[data-category="audio"]').click();
  assert.equal(await page.locator(".tool-group").count(), 1);
  assert.equal(await page.locator(".tool-group h2").textContent(), "Audio");
  await page.goto(`${base}/features?category=pdfs`);
  await ready(page);
  assert.equal(await page.locator(".tool-group h2").textContent(), "PDFs");
  await page.locator('.format-choice[data-category="video"]').click();
  assert.equal(await page.locator(".tool-group h2").textContent(), "Video");
  await page.locator("#directory-heading").focus();
  await page.keyboard.press("/");
  assert(
    await page
      .locator("#tool-search")
      .evaluate((el) => el === document.activeElement),
  );
  // Every catalogue row is a card with its own operation tile. The default
  // view lists only tools that work today.
  await page.locator('.format-choice[data-category="all"]').click();
  const cards = await page.locator(".tool-card").count();
  const catalogue = JSON.parse(await readFile(resolve(import.meta.dirname, "../features.json"), "utf8"));
  assert.equal(cards, catalogue.categories.reduce((n, c) => n + c.tools.filter((t) => t.status === "source").length, 0));
  // Cards are uniform: an icon, a name and one short line; the card's title
  // is the app's own description of the tool.
  const card = page.locator('.tool-card[data-tool="convert"]');
  assert.equal(await card.getAttribute("title"), catalogue.studio_tools.find((t) => t.id === "convert").description);
  assert.equal(await card.locator("a.tool-card-link").getAttribute("href"), "/convert-images");
  assert.equal(await page.locator(".tool-card-link").count(), cards, "Every tool links to its guide or its own page");
  assert(await page.locator(".tool-card-link").evaluateAll(links => links.every(link => {
    const icon = link.querySelector(".tool-operation-icon").getBoundingClientRect();
    const heading = link.querySelector("h3").getBoundingClientRect();
    return heading.left - icon.right >= 8;
  })), "Linked card headings need space after their icons");
  assert(await page.locator(".tool-group-heading").first().evaluate(e => getComputedStyle(e).borderBottomWidth === "0px"), "Category heading should have no divider");
  assert(await card.evaluate(e => parseFloat(getComputedStyle(e).minHeight) <= 106), "Tool cards should stay compact");
  const cardsFit = await page.locator(".tool-card").evaluateAll((els) => els.filter((e) => e.offsetParent).every((e) => e.scrollHeight <= e.clientHeight + 2 && e.scrollWidth <= e.clientWidth + 2));
  assert(cardsFit, "Compact tool cards must not clip their content");
  assert.equal(await page.locator(".tool-card .tool-operation-icon svg").count(), cards);
  assert(await page.locator(".tool-card .tool-operation-icon").evaluateAll(els => els.every(e => {
    const a = e.getBoundingClientRect(), b = e.querySelector("svg").getBoundingClientRect();
    return Math.abs(a.width - a.height) < 1 && Math.abs(b.width - b.height) < 1 && Math.abs(a.width - b.width) < 1;
  })), "Operation artwork must fit square icon slots");
  await card.hover();
  await page.waitForTimeout(350);
  assert(await card.evaluate(e => getComputedStyle(e).transform !== "none"), "Card hover lift must be present");
  checks.push(
    "Tool search, availability intersection, empty/reset, linked categories and icon cards",
  );
  await page.goto(base);
  await ready(page);
  await page.locator("#wirl").scrollIntoViewIfNeeded();
  // The sample is draggable once its manifest has loaded and its size is shown (its name is its visible text).
  await page.waitForFunction(() => /KB/.test(document.querySelector("#sample-file").textContent));
  assert.equal(
    Math.round((await page.locator(".site-header").boundingBox()).y),
    0,
  );
  assert.equal(await page.locator(".demo-footnote").count(), 0);
  assert.equal(
    await page.locator(".sample-thumbnail").evaluate((image) => {
      const canvas = document.createElement("canvas");
      canvas.width = 1;
      canvas.height = 1;
      const context = canvas.getContext("2d");
      context.drawImage(image, 0, 0);
      return context.getImageData(0, 0, 1, 1).data[3];
    }),
    0,
    "Sample thumbnail must have a transparent background",
  );
  await page.locator(".preview-info summary").click();
  assert(await page.locator(".preview-info").evaluate((el) => el.open));
  await page.keyboard.press("Escape");
  assert.equal(
    await page.locator(".preview-info").evaluate((el) => el.open),
    false,
  );
  await page.evaluate(() => {
    window.__nativeImageDrags = 0;
    document.addEventListener("dragstart", () => window.__nativeImageDrags++);
  });
  await page.evaluate(() =>
    document.querySelector("#sample-file").scrollIntoView({ block: "center", behavior: "instant" }),
  );
  // Smooth scrolling can still be moving on a slow machine; measure once it stops.
  await page.evaluate(
    () =>
      new Promise((resolve) => {
        let last = -1;
        let still = 0;
        const tick = () => {
          still = scrollY === last ? still + 1 : 0;
          last = scrollY;
          if (still >= 6) resolve();
          else requestAnimationFrame(tick);
        };
        tick();
      }),
  );
  const source = page.locator("#sample-file"),
    image = await source.locator("img").boundingBox(),
    target = await page.locator('[data-action="webp"]').boundingBox();
  const x = image.x + image.width / 2,
    y = image.y + image.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 80, y - 40, { steps: 8 });
  await page.locator(".drag-preview strong").waitFor({ timeout: 5000 });
  assert.equal(
    await page.locator(".drag-preview strong").textContent(),
    "earth.png",
  );
  assert.equal(
    await page.locator(".drag-preview .file-extension").textContent(),
    "PNG",
  );
  assert.equal(await page.locator(".drag-preview img").count(), 1);
  assert(
    (await page.locator(".drag-preview").boundingBox()).height > 100,
    "Only a thumbnail was picked up",
  );
  await capture(page, "complete-file-pickup");
  assert.equal(
    await page.evaluate(() => window.__nativeImageDrags),
    0,
    "Browser-native image dragging took over",
  );
  await page.mouse.move(
    target.x + target.width / 2,
    target.y + target.height / 2,
    { steps: 16 },
  );
  await page.mouse.up();
  await page.locator('#demo-scene[data-state="done"]').waitFor();
  assert.equal(await page.locator(".drag-preview").count(), 0);
  assert.equal(await page.locator("#output-name").textContent(), "earth.webp");
  await capture(page, "complete-file-drop");
  const awaited = page.waitForEvent("download");
  await page.locator("#save-sample").click();
  const download = await awaited;
  const samples = JSON.parse(
    await readFile(resolve(web, "samples/manifest.json"), "utf8"),
  );
  assert.equal(download.suggestedFilename(), samples.actions.webp.filename);
  assert.equal(
    createHash("sha256")
      .update(await readFile(await download.path()))
      .digest("hex"),
    samples.actions.webp.sha256,
  );
  checks.push(
    "Nested photograph pickup moves the complete file and downloads the verified prepared output",
  );
  await source.focus();
  await page.keyboard.press("Enter");
  assert(
    await page
      .locator('[data-action="resize"]')
      .evaluate((e) => e === document.activeElement),
  );
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await page.locator("#output-name").filter({ hasText: "earth.jpg" }).waitFor();
  await page.keyboard.press("Escape");
  assert.equal(
    await page.locator("#demo-scene").getAttribute("data-state"),
    "ready",
  );
  // Six positions; the last opens Studio in the app and makes no file here.
  assert.equal(await page.locator(".wheel-action").count(), 6);
  await page.locator('[data-action="more"]').click();
  await page.locator("#demo-status").filter({ hasText: "Filewirl Studio" }).waitFor();
  assert(await page.locator("#save-sample").isHidden());
  await page.locator('[data-action="pdf"]').click();
  await page.locator("#output-name").filter({ hasText: "earth.pdf" }).waitFor();
  await page.keyboard.press("Escape");
  await page.locator("#play-demo").click();
  await page.waitForTimeout(90);
  await page.locator("#reset-demo").click();
  await page.waitForTimeout(1000);
  assert.equal(await page.locator(".drag-preview").count(), 0);
  assert.equal(
    await page.locator("#demo-scene").getAttribute("data-state"),
    "ready",
  );
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.locator("#play-demo").click();
  await page.locator('#demo-scene[data-state="done"]').waitFor();
  assert.deepEqual(
    await page.evaluate(() =>
      document
        .getAnimations()
        .filter((a) => a.playState === "running")
        .map((a) => `${a.transitionProperty ?? a.animationName} on ${a.effect?.target?.tagName}.${a.effect?.target?.className}`),
    ),
    [],
    "Reduced motion must leave no running animations",
  );
  checks.push(
    "Keyboard selection/reset, animation interruption and reduced motion",
  );
  const releases = JSON.parse(
    await readFile(resolve(web, "downloads.json"), "utf8"),
  );
  await page.goto(`${base}/download`);
  await ready(page);
  for (const platform of releases.platforms) {
    await page
      .locator(`input[name="platform"][value="${platform.id}"]`)
      .check();
    const artifact = platform.artifacts.find((a) => a.verified);
    if (artifact)
      assert.equal(await page.locator("#download-primary").getAttribute("href"), artifact.url);
    else {
      assert.equal(await page.locator("#download-primary").count(), 0);
      assert(await page.locator(".build-pending").isVisible());
      assert.equal(await page.locator(".install").isVisible(), false, "Install steps wait for a published installer");
    }
  }
  checks.push(
    "Platform selector offers verified installers and never substitutes a source ZIP",
  );
  // The main download card stays free of checksum and terminal noise.
  await page.locator('input[name="platform"][value="macos"]').check();
  assert.equal(await page.locator("#download-sha, #verify-command, #download-checksum").count(), 0);
  assert.equal(await page.locator(".quick-install").getAttribute("open"), null);
  await page.locator(".quick-install summary").click();
  assert(await page.locator(".quick-command code").isVisible());
  checks.push("Download keeps optional verified terminal instructions collapsed until requested");
  // Studio screenshots follow the system setting, a saved choice and the toggle.
  for (const [system, saved, want] of [
    ["dark", null, "dark"],
    ["light", null, "light"],
    ["light", "dark", "dark"],
    ["dark", "light", "light"],
  ]) {
    const themed = await browser.newContext({ colorScheme: system, viewport: { width: 1280, height: 900 }, reducedMotion: "reduce" });
    if (saved) await themed.addInitScript((value) => localStorage.setItem("filewirl-theme", value), saved);
    const shots = await themed.newPage();
    await shots.goto(base);
    await shots.waitForFunction((theme) => new RegExp(`studio-home-${theme}`).test(document.querySelector(".showcase-panel:not([hidden]) img").currentSrc), want);
    if (!saved) {
      await shots.locator(".theme-toggle").click();
      const flipped = want === "dark" ? "light" : "dark";
      await shots.waitForFunction((theme) => new RegExp(`studio-home-${theme}`).test(document.querySelector(".showcase-panel:not([hidden]) img").currentSrc), flipped);
    }
    await themed.close();
  }
  checks.push("Screenshots swap between real light and dark captures with the system setting, a saved choice and the manual toggle");
  await page.goto(base);
  await ready(page);
  const tab = page.getByRole("tab", { name: "Search" });
  await tab.scrollIntoViewIfNeeded();
  await tab.click();
  assert(await page.locator("#panel-search").isVisible());
  await page.locator("#panel-home").waitFor({ state: "hidden" });
  await tab.press("ArrowRight");
  assert.equal(await page.getByRole("tab", { name: "Home" }).getAttribute("aria-selected"), "true");
  const pause = page.locator("[data-slide-pause]");
  if (await pause.isVisible()) {
    await pause.click();
    assert.equal(await pause.getAttribute("aria-label"), "Resume screenshot rotation");
    const selected = await page.locator("[data-showcase]").getAttribute("data-slide");
    await page.waitForTimeout(6000);
    assert.equal(await page.locator("[data-showcase]").getAttribute("data-slide"), selected);
    await pause.click();
    assert.equal(await pause.getAttribute("aria-label"), "Pause screenshot rotation");
  }
  await page.locator(".showcase-ghost").waitFor({ state: "detached" });
  assert.equal(await page.locator(".showcase-panel:not([hidden]) .screen").evaluate(el => getComputedStyle(el).animationName), "none");
  const faqStack = page.locator(".faq-list.has-columns").first();
  if (await faqStack.count()) {
    const first = faqStack.locator(".faq-column").first().locator("details").first();
    const second = faqStack.locator(".faq-column").last().locator("details").nth(1);
    const before = await second.evaluate(el => el.getBoundingClientRect().top + scrollY);
    await first.evaluate(el => el.open = true);
    const after = await second.evaluate(el => el.getBoundingClientRect().top + scrollY);
    if (await faqStack.evaluate(el => getComputedStyle(el).gridTemplateColumns.split(" ").length === 2)) assert(Math.abs(before - after) < 2, "opening one FAQ must not move the other column");
  }
  checks.push("Studio screenshot tabs and pause control work by mouse and keyboard");
  await context.close();
  // Installer selection is exercised with download responses, without publishing fixtures.
  for (const [platformId, platformName, extension] of [
    ["macos", "MacIntel", "dmg"],
    ["windows", "Win32", "exe"],
    ["linux", "Linux x86_64", "AppImage"],
  ]) {
    const installerContext = await browser.newContext({
      acceptDownloads: true,
    });
    await installerContext.addInitScript((platform) => {
      Object.defineProperty(navigator, "platform", { value: platform });
      Object.defineProperty(navigator, "userAgentData", { value: undefined });
    }, platformName);
    const installerPage = await installerContext.newPage();
    const fixture = structuredClone(releases);
    const fileName = `Filewirl-test.${extension}`;
    const assetUrl = `https://github.com/RohitPulamarasetty/filewirl/releases/download/vtest/${fileName}`;
    const selected = fixture.platforms.find((p) => p.id === platformId);
    selected.artifacts = [
      {
        verified: true,
        url: assetUrl,
        sha256: "a".repeat(64),
        version: "test",
        bytes: 1024,
        format: extension,
        architecture: "test fixture",
      },
    ];
    await installerPage.route("**/downloads.json", (route) =>
      route.fulfill({ json: fixture }),
    );
    await installerPage.route(assetUrl, (route) =>
      route.fulfill({
        body: "fixture-installer",
        headers: {
          "content-type": "application/octet-stream",
          "content-disposition": `attachment; filename="${fileName}"`,
        },
      }),
    );
    await installerPage.goto(`${base}/download`);
    await installerPage
      .locator(`input[name="platform"][value="${platformId}"]:checked`)
      .waitFor();
    assert.equal(
      await installerPage.locator("#download-primary span").textContent(),
      "Download",
    );
    assert.equal(
      await installerPage.locator("#download-primary").getAttribute("href"),
      assetUrl,
    );
    const downloadEvent = installerPage.waitForEvent("download");
    await installerPage.locator("#download-primary").click();
    assert.equal((await downloadEvent).suggestedFilename(), fileName);
    await installerPage.unroute("**/downloads.json");
    selected.artifacts[0].url = assetUrl.replace(/\.[^.]+$/, ".zip");
    await installerPage.route("**/downloads.json", (route) =>
      route.fulfill({ json: fixture }),
    );
    await installerPage.reload();
    await installerPage.locator("#platform-options input").first().waitFor();
    assert.equal(await installerPage.locator("#download-primary").count(), 0);
    await installerPage.unroute("**/downloads.json");
    await installerPage.route("**/downloads.json", (route) =>
      route.fulfill({ status: 503, body: "Unavailable" }),
    );
    await installerPage.reload();
    await installerPage
      .getByText(/Download information could not be loaded/)
      .waitFor();
    assert.equal(await installerPage.locator("#download-primary").count(), 0);
    await installerContext.close();
  }
  checks.push(
    "OS detection and real download events select DMG/EXE/AppImage fixtures; wrong formats and unavailable registries cannot download source archives",
  );
  {
    // The demonstration plays by itself, once, when the visitor reaches it.
    const auto = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    await auto.addInitScript(() => Object.defineProperty(navigator, "webdriver", { get: () => false }));
    const autoPage = await auto.newPage();
    await autoPage.goto(base);
    await ready(autoPage);
    assert.equal(await autoPage.locator("#demo-scene").getAttribute("data-state"), "ready", "Wirl waits until it is reached");
    await autoPage.locator("#wirl").scrollIntoViewIfNeeded();
    await autoPage.locator('#demo-scene[data-state="done"]').waitFor({ timeout: 15000 });
    await auto.close();
    checks.push("Wirl demonstration plays by itself when its section is reached");
  }
  {
    // Hero download button, status tag and Releases link follow the visitor's system and GitHub.
    for (const [system, label] of [["MacIntel", "macOS"], ["Win32", "Windows"], ["Linux x86_64", "Linux"]]) {
      const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
      await ctx.addInitScript((value) => Object.defineProperty(navigator, "platform", { get: () => value }), system);
      await ctx.addInitScript(() => Object.defineProperty(navigator, "userAgentData", { get: () => undefined }));
      const sys = await ctx.newPage();
      await sys.goto(base);
      await ready(sys);
      // Each system with a published installer is offered it by name.
      const name = `Download for ${label}`;
      await sys.locator(`a[data-download][href="/download#${label.toLowerCase()}"]`).first().filter({ hasText: name }).waitFor();
      await ctx.close();
    }
    const gh = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const ghPage = await gh.newPage();
    const outside = [];
    ghPage.on("request", (r) => !r.url().startsWith(base) && outside.push(r.url()));
    await ghPage.goto(base);
    await ready(ghPage);
    await ghPage.locator("[data-star-label]").filter({ hasText: /star/ }).waitFor();
    const downloadsText = await ghPage.locator("[data-count-downloads]").filter({ hasText: /download/ }).textContent();
    assert.match(downloadsText, /^\d[\d.,]*[KM]? downloads?$/, "Download counter reads like 32 downloads or 1.2K downloads");
    assert.equal(await ghPage.locator("[data-count-icon]").isVisible(), true);
    // Both counters share one pill, one line height and one text style.
    const sameLine = await ghPage.evaluate(() => {
      const a = document.querySelector("[data-star-label]").getBoundingClientRect();
      const b = document.querySelector("[data-count-downloads]").getBoundingClientRect();
      return Math.abs(a.top + a.height / 2 - (b.top + b.height / 2)) < 2;
    });
    assert.ok(sameLine, "Stars and downloads sit on one line");
    assert.deepEqual(await ghPage.locator(".nav-links a[href^='/']").allTextContents(), ["Features", "Wirl", "Docs", "Blog", "Compare", "Download", "About"]);
    assert.equal(await ghPage.locator("[data-status-pill]").getAttribute("href"), "https://github.com/RohitPulamarasetty/filewirl");
    assert.equal(await ghPage.locator("[data-status-pill] b").textContent(), "Open source");
    const unsafe = await ghPage.locator('a[href^="http"]:not([download])').evaluateAll((els) =>
      els.filter((a) => new URL(a.href).origin !== location.origin && (a.target !== "_blank" || !/noopener/.test(a.rel))).map((a) => a.href),
    );
    assert.deepEqual(unsafe, [], "External links open in a new tab with noopener");
    assert.deepEqual(outside, [], "Star count comes from this site, not GitHub");
    await gh.close();
    // Large numbers are shortened, a failed or malformed file leaves the counters out, and nothing breaks.
    for (const [label, body, want] of [
      ["large", JSON.stringify({ stars: 1234, downloads: 10500 }), ["1.2K stars on GitHub", "10.5K downloads"]],
      ["one", JSON.stringify({ stars: 1, downloads: 1 }), ["1 star on GitHub", "1 download"]],
      ["zero downloads", JSON.stringify({ stars: 5, downloads: 0 }), ["5 stars on GitHub", null]],
      ["malformed", "not json", ["Star on GitHub", null]],
      ["fail", null, ["Star on GitHub", null]],
    ]) {
      const ctx = await browser.newContext({ viewport: { width: 390, height: 800 }, colorScheme: "dark" });
      const page = await ctx.newPage();
      await page.route("**/github-stats.json", (route) => (body === null ? route.abort() : route.fulfill({ body, contentType: "application/json" })));
      await page.goto(base);
      await ready(page);
      await page.waitForTimeout(400);
      assert.equal((await page.locator("[data-star-label]").textContent()).trim(), want[0], `stars: ${label}`);
      const dl = page.locator("[data-count-downloads]");
      if (want[1]) assert.equal((await dl.textContent()).trim(), want[1], `downloads: ${label}`);
      else assert.equal(await dl.isVisible(), false, `downloads hidden: ${label}`);
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      assert.ok(overflow <= 0, `no sideways scroll on a phone: ${label}`);
      await ctx.close();
    }
    checks.push("Stars and downloads counters share one pill, shorten large numbers and fail quietly");
    // The demonstration shows a different action on every run.
    const demo = await browser.newContext({ viewport: { width: 1280, height: 800 }, reducedMotion: "reduce" });
    const demoPage = await demo.newPage();
    await demoPage.goto(base);
    await ready(demoPage);
    await demoPage.waitForFunction(() => !document.querySelector("#play-demo").disabled);
    const seen = [];
    for (let i = 0; i < 4; i++) {
      await demoPage.locator("#play-demo").click();
      await demoPage.locator('#demo-scene[data-state="done"]').waitFor();
      seen.push(await demoPage.locator("#output-name").textContent());
      await demoPage.locator("#reset-demo").click();
    }
    assert(seen.every((name, i) => i === 0 || name !== seen[i - 1]), `Consecutive demos differ: ${seen}`);
    await demo.close();
    checks.push("Hero button, tag and Releases link follow the system and GitHub; external links open in new tabs; Wirl varies its demonstration");
  }
  const touch = await browser.newContext({
      viewport: { width: 390, height: 844 },
      hasTouch: true,
      isMobile: true,
      reducedMotion: "reduce",
    }),
    mobile = await touch.newPage();
  await mobile.goto(base);
  await ready(mobile);
  await mobile.locator("#sample-file").scrollIntoViewIfNeeded();
  const a = await mobile.locator("#sample-file img").boundingBox(),
    z = await mobile.locator('[data-action="jpeg"]').boundingBox(),
    cdp = await touch.newCDPSession(mobile);
  const sx = a.x + a.width / 2,
    sy = a.y + a.height / 2,
    tx = z.x + z.width / 2,
    ty = z.y + z.height / 2;
  assert(ty >= 0 && ty < 844);
  await cdp.send("Input.dispatchTouchEvent", {
    type: "touchStart",
    touchPoints: [{ x: sx, y: sy, id: 1 }],
  });
  for (let i = 1; i <= 12; i++) {
    await cdp.send("Input.dispatchTouchEvent", {
      type: "touchMove",
      touchPoints: [
        { x: sx + ((tx - sx) * i) / 12, y: sy + ((ty - sy) * i) / 12, id: 1 },
      ],
    });
    await mobile.waitForTimeout(17);
  }
  await cdp.send("Input.dispatchTouchEvent", {
    type: "touchEnd",
    touchPoints: [],
  });
  await mobile.locator('#demo-scene[data-state="done"]').waitFor();
  assert.equal(await mobile.locator("#output-name").textContent(), "earth.jpg");
  // Chromium may suppress the compatibility click after a touch drag. The
  // direct tap must work from pointer events even when no click reaches it.
  await mobile.evaluate(() =>
    document.addEventListener(
      "click",
      (event) => {
        if (event.target.closest(".wheel-action"))
          event.stopImmediatePropagation();
      },
      true,
    ),
  );
  await mobile.locator('[data-action="resize"]').tap();
  await mobile.waitForFunction(
    () =>
      document.querySelector("#output-name").textContent === "earth-256.png",
  );
  assert.equal(
    await mobile.locator("#output-name").textContent(),
    "earth-256.png",
  );
  checks.push("Touch drag from the photograph and direct tap alternative");
  const faq = mobile.getByText("Which file types does Filewirl support?", { exact: true });
  await faq.scrollIntoViewIfNeeded();
  await faq.tap();
  assert.equal(
    await mobile
      .locator(".faq-list details").filter({has:mobile.getByText("Which file types does Filewirl support?",{exact:true})})
      .getAttribute("open"),
    "",
  );
  await faq.focus();
  await mobile.keyboard.press("Enter");
  assert.equal(
    await mobile
      .locator(".faq-list details").filter({has:mobile.getByText("Which file types does Filewirl support?",{exact:true})})
      .getAttribute("open"),
    null,
  );
  await capture(mobile, "workflow-mobile");
  checks.push("Workflow FAQ supports touch and native keyboard disclosure");
  await mobile.goto(base);
  await ready(mobile);
  assert.equal(await mobile.locator("#site-menu").evaluate((el) => getComputedStyle(el).visibility), "hidden");
  await mobile.locator(".menu-button").tap();
  assert.equal(await mobile.locator(".menu-button").getAttribute("aria-expanded"), "true");
  await mobile.locator("#site-menu a").first().waitFor({ state: "visible" });
  await capture(mobile, "menu-mobile");
  await mobile.touchscreen.tap(16, 620);
  assert.equal(await mobile.locator(".menu-button").getAttribute("aria-expanded"), "false");
  await mobile.locator(".menu-button").tap();
  await mobile.keyboard.press("Escape");
  assert.equal(await mobile.locator(".menu-button").getAttribute("aria-expanded"), "false");
  await mobile.locator(".menu-button").tap();
  await mobile.locator("#site-menu").getByRole("link", { name: "About", exact: true }).tap();
  await mobile.waitForURL("**/about");
  {
    const ctx = await browser.newContext({ viewport: { width: 568, height: 320 }, hasTouch: true, isMobile: true, reducedMotion: "reduce" });
    const p = await ctx.newPage();
    await p.goto(base);
    await ready(p);
    await p.locator(".menu-button").tap();
    const last = p.locator("#site-menu a").last();
    await last.scrollIntoViewIfNeeded();
    const box = await last.boundingBox();
    assert(box.y >= 0 && box.y + box.height <= 320, "The last menu link can be reached on a short screen");
    await ctx.close();
  }
  checks.push("Mobile menu opens, lists the pages and navigates");
  {
    // Scrolling while the demonstration file travels must not strand it away from the Wirl.
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const p = await ctx.newPage();
    await p.goto(`${base}/`);
    await ready(p);
    await p.evaluate(() => document.querySelector("#demo-scene").scrollIntoView({ block: "center", behavior: "instant" }));
    await p.waitForFunction(() => !document.querySelector("#play-demo").disabled);
    await p.locator("#play-demo").click();
    await p.waitForTimeout(250);
    await p.mouse.wheel(0, 260);
    await p.locator("#sample-output:not([hidden])").waitFor({ state: "attached" });
    await p.waitForFunction(() => document.querySelector("#demo-scene").dataset.state === "done", null, { timeout: 5000 });
    assert.equal(await p.locator(".drag-preview").count(), 0, "No stray file may remain after the demonstration");
    // Mid-flight the file stays on the Wirl, not at its old viewport position.
    await p.evaluate(() => scrollTo(0, 0));
    await p.evaluate(() => document.querySelector("#demo-scene").scrollIntoView({ block: "center", behavior: "instant" }));
    await p.locator("#play-demo").click();
    await p.waitForTimeout(200);
    await p.mouse.wheel(0, 200);
    await p.waitForTimeout(250);
    const gap = await p.evaluate(() => {
      const f = document.querySelector(".drag-preview")?.getBoundingClientRect();
      const w = document.querySelector("#wheel, .wirl")?.getBoundingClientRect();
      return f && w ? Math.abs(f.top + f.height / 2 - (w.top + w.height / 2)) : 0;
    });
    assert(gap < 300, `File drifted ${gap}px from the Wirl while scrolling`);
    await ctx.close();
    checks.push("Scrolling during the Wirl demonstration keeps the file with the wheel");
  }
  for (const clean of ["/", "/features", "/download", "/about"]) {
    const legacy = await fetch(`${base}${clean === "/" ? "/index.html" : clean + ".html"}?x=1`, { redirect: "manual" });
    assert.equal(legacy.status, 308);
    assert.equal(legacy.headers.get("location"), `${clean}?x=1`);
  }
  checks.push("Legacy .html addresses redirect permanently to clean URLs and keep the query");
  for (const [name, [w, h]] of Object.entries({ desktop: [1280, 800], phone: [390, 844] })) {
    const ctx = await browser.newContext({ viewport: { width: w, height: h } });
    const p = await ctx.newPage();
    for (const start of ["/", "/features", "/download", "/about"]) {
      await p.goto(`${base}${start}`);
      await ready(p);
      await p.locator('.site-footer a[rel="author"]').click();
      await p.waitForURL("**/about#creator");
      await p.waitForFunction(() => {
        const t = document.querySelector("#creator-title").getBoundingClientRect().top;
        return t > 0 && t < innerHeight;
      });
      await p.waitForTimeout(900);
      const clearance = await p.evaluate(() => ({
        top: document.querySelector("#creator-title").getBoundingClientRect().top,
        header: document.querySelector(".site-header").getBoundingClientRect().bottom,
      }));
      assert(clearance.top >= clearance.header, `Creator heading hidden under the header from ${start} on ${name}`);
    }
    await p.goto(`${base}/about#creator`);
    await ready(p);
    await p.waitForTimeout(900);
    const direct = await p.evaluate(() => ({ top: document.querySelector("#creator").getBoundingClientRect().top, header: document.querySelector(".site-header").getBoundingClientRect().bottom }));
    assert(direct.top >= 0 && direct.top < 200, `Direct /about#creator must show the creator heading ${JSON.stringify(direct)} ${name}`);
    await ctx.close();
  }
  checks.push("Footer creator link and /about#creator land on the creator section below the header, on desktop and phone");
  // Release data arrives after first paint. On a slow connection it must not move the page.
  for (const width of [360, 768, 1280]) {
    const context = await browser.newContext({ viewport: { width, height: 800 } });
    const slow = await context.newPage();
    await slow.addInitScript(() => {
      window.__cls = 0;
      new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) if (!entry.hadRecentInput) window.__cls += entry.value;
      }).observe({ type: "layout-shift", buffered: true });
    });
    await slow.route("**/downloads.json", async (route) => {
      await new Promise((r) => setTimeout(r, 800));
      await route.continue();
    });
    await slow.goto(`${base}/download`, { waitUntil: "domcontentloaded" });
    await slow.waitForTimeout(300);
    assert.equal(await slow.locator(".download-wrap[data-loading]").count(), 1, "Placeholder stays hidden until release data arrives");
    await slow.locator("#download-builds .build").first().waitFor();
    await slow.waitForTimeout(500);
    assert.equal(await slow.locator(".download-wrap[data-loading]").count(), 0);
    const shift = await slow.evaluate(() => window.__cls);
    assert(shift < 0.05, `Download page layout shift ${shift} at ${width}px`);
    await context.close();
  }
  checks.push("Download page keeps layout shift under 0.05 at 360, 768 and 1280 px when release data arrives late");
  await touch.close();
  assert.deepEqual(errors, []);
  console.log(checks.map((s) => `✓ ${s}`).join("\n"));
  console.log(`Initial resource transfer: ${resourceBytes} bytes.`);
} } finally {
  await browser?.close();
  await new Promise((r) => server.close(r));
}
