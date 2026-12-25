// Responsiveness audit: screenshots every Studio page and workspace at several
// window sizes, both themes and interface scales, and reports measurable
// layout problems (page overflow, clipped labels, controls smaller than 24 px,
// controls outside the window). IPC doubles stand in for the native side, so
// this audits layout only; native behaviour is verified in the installed app.
//
//   node scripts/capture-ui-audit.mjs OUTPUT_DIR [--quick] [--only=home,convert] [--size=standard] [--theme=dark]
//
// --size and --theme split the run into parts that can go side by side, each
// with its own output folder.
//
// OUTPUT_DIR must be outside the repository: screenshots are review material,
// not source.
import { createServer } from "node:http";
import { readFile, stat, mkdir, writeFile } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { chromium } from "../website/node_modules/playwright/index.mjs";
import { studioDoubles } from "./studio-doubles.mjs";
import { officeFixtureBase64 } from "./office-fixture.mjs";
const root = resolve(import.meta.dirname, "..");
const out = process.argv[2] && resolve(process.argv[2]);
if (!out || out.startsWith(root + sep)) throw Error("Give an output folder outside the repository.");
const quick = process.argv.includes("--quick");
const only = process.argv.find((a) => a.startsWith("--only="))?.slice(7).split(",");
const pick = (flag, all) => { const v = process.argv.find((a) => a.startsWith(`--${flag}=`))?.slice(flag.length + 3); return v ? all.filter((x) => (Array.isArray(x) ? x[0] : x) === v) : all; };
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(root, "apps/studio/dist"));
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  try {
    const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
    if (!path.startsWith(web + sep) || !types[extname(path)] || !(await stat(path)).isFile()) throw Error();
    res.writeHead(200, { "content-type": types[extname(path)], "cache-control": "no-store" });
    res.end(await readFile(path));
  } catch {
    res.writeHead(404);
    res.end();
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const preview = "data:image/png;base64," + (await readFile(resolve(root, "website/samples/thumbnail.png"))).toString("base64");
const officeBytes = await officeFixtureBase64();

const sizes = quick
  ? [["small", 360, 640], ["standard", 1280, 800]]
  : [
      ["small", 360, 640],
      ["narrow", 640, 720],
      ["compact", 1024, 768],
      ["standard", 1280, 800],
      ["large", 1440, 900],
      ["full-hd", 1920, 1080],
      ["quad-hd", 2560, 1440],
      ["4k", 3840, 2160],
    ];
const scales = quick ? [1] : [1, 1.4];
const pages = [
  ["home", null],
  ["all-tools", "all tools"],
  ["images", "images"],
  ["selection", "images"],
  ["pdf", "pdf"],
  ["utilities", "file utilities"],
  ["history", "history"],
  ["settings", "settings"],
  ...["Appearance", "Files and output", "Performance", "Wirl and startup", "Privacy and history", "Updates", "Keyboard shortcuts", "Advanced"].map((tab) => [`settings-${tab.split(" ")[0].toLowerCase()}`, "settings", tab]),
  ["about", null, "About Filewirl"],
  ["convert", "convert images"],
  ["compress", "compress images"],
  ["resize", "resize images"],
  ["crop", "crop images"],
  ["watermark", "watermark images"],
  ["combine", "combine images"],
  ["split", "split image"],
  ["animation", "extract gif frames"],
  ["metadata", "image metadata"],
  ["colour", "adjust colours"],
  ["images-pdf", "images to pdf"],
  ["pdf-organise", "organise pdf pages"],
  ["editor", "images"],
  ["documents", "convert documents"],
  ["csv", "clean csv"],
  ["archive", "create an archive"],
  ["audio", "convert audio"],
  ["rename", "rename files"],
];

await mkdir(out, { recursive: true });
const problems = [];
const browser = await chromium.launch({ headless: true });
try {
  for (const [sizeName, width, height] of pick("size", sizes))
    for (const theme of pick("theme", ["light", "dark"]))
      for (const scale of scales) {
        if (scale !== 1 && theme === "dark") continue;
        // Native interface scale zooms the webview like page zoom: the layout sees a
        // smaller CSS viewport at a higher pixel ratio, and media queries respond.
        const context = await browser.newContext({ viewport: { width: Math.round(width / scale), height: Math.round(height / scale) }, deviceScaleFactor: scale, colorScheme: theme, reducedMotion: "reduce" });
        await context.addInitScript(studioDoubles, { preview, scale, officeBytes });
        const page = await context.newPage();
        const errors = [];
        let current = "start";
        page.on("pageerror", (e) => errors.push(`${current}: ${e.message} ${e.stack?.split("\n")[1]?.trim() ?? ""}`));
        await page.goto(base);
        await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
        // Two images selected, as after Choose files.
        await page.getByRole("button", { name: "Choose files", exact: true }).click();
        await page.waitForTimeout(150);
        for (const [name, query, open] of pages.filter(([n]) => !only || n === "home" || only.includes(n))) {
          current = name;
          if (query) {
            // On Home, ⌘K focuses Home's own search; elsewhere it opens the palette.
            await page.keyboard.press("Control+k");
            const palette = page.getByRole("dialog", { name: "Search Filewirl" });
            const onHome = !(await palette.isVisible());
            const box = onHome ? page.getByRole("combobox", { name: "Find the right tool" }) : palette.getByRole("combobox");
            await box.waitFor();
            await box.fill(query);
            await page.keyboard.press("Enter");
            if (!onHome) await palette.waitFor({ state: "hidden" });
          } else {
            await page.keyboard.press("Control+1");
          }
          // A section of Settings, or About, which opens over the page.
          if (open) {
            const button = page.getByRole("button", { name: open, exact: true }).first();
            // A small window has no sidebar: About is reached through Settings.
            if (name === "about" && !(await button.isVisible())) {
              await page.keyboard.press("Control+k");
              await page.getByRole("combobox").first().fill("settings");
              await page.keyboard.press("Enter");
              await page.getByRole("button", { name: "Advanced", exact: true }).first().click();
            }
            await button.click();
          }
          // The selection summary expanded, as after clicking "2 images selected".
          if (name === "selection") await page.getByRole("button", { name: /images? selected/ }).click();
          // Every edit at once, with the ICO options that add the most settings.
          // Files chosen, so the tool's settings show.
          if (["documents", "csv", "archive", "audio", "rename"].includes(name)) {
            await page.getByRole("button", { name: "Choose files", exact: true }).first().click({ timeout: 1500 }).catch(() => {});
            await page.waitForTimeout(200);
          }
          if (name === "editor") {
            await page.getByRole("button", { name: "Full image editor" }).click();
            await page.getByRole("button", { name: "ICO", exact: true }).click().catch(() => {});
          }
          await page.waitForTimeout(250);
          const label = `${name}-${sizeName}-${theme}-${scale}x`;
          await page.screenshot({ path: resolve(out, `${label}.png`), fullPage: false });
          const found = await page.evaluate(() => {
            const issues = [];
            const doc = document.documentElement;
            if (doc.scrollWidth > innerWidth + 1) issues.push(`page scrolls sideways by ${doc.scrollWidth - innerWidth}px`);
            // What a list item shows stays inside it, or it covers its neighbours.
            for (const item of document.querySelectorAll("li")) {
              const box = item.getBoundingClientRect();
              if (!box.width || getComputedStyle(item).overflow !== "visible") continue;
              for (const el of item.querySelectorAll("*")) {
                const r = el.getBoundingClientRect(), s = getComputedStyle(el);
                if (!r.width || s.position === "absolute" || s.visibility === "hidden" || el.closest(".sr-only, svg svg, [hidden]")) continue;
                let clipped = false;
                for (let p = el.parentElement; p !== item; p = p.parentElement) clipped ||= getComputedStyle(p).overflow !== "visible";
                if (!clipped && (r.right > box.right + 3 || r.left < box.left - 3 || r.bottom > box.bottom + 3 || r.top < box.top - 3)) {
                  issues.push(`list item contents spill out: ${el.tagName.toLowerCase()}.${el.classList[0] ?? ""} “${item.innerText.trim().slice(0, 24).replace(/\s+/g, " ")}”`);
                  break;
                }
              }
            }
            const visible = (el) => {
              const r = el.getBoundingClientRect();
              const s = getComputedStyle(el);
              // Visually hidden labels (1 × 1 px) are for screen readers, not layout.
              return r.width > 1 && r.height > 1 && !el.closest(".sr-only") && s.visibility !== "hidden" && !el.closest("[hidden], [inert], dialog:not([open])");
            };
            const name = (el) => (el.getAttribute("aria-label") || el.textContent || "").trim().replace(/\s+/g, " ").slice(0, 40);
            // Chromium reports rectangles already scaled by CSS zoom.
            const zoom = 1;
            for (const el of document.querySelectorAll("button, a[href], input, select, [role=option], [role=tab], [role=switch], summary")) {
              if (!visible(el)) continue;
              const r = el.getBoundingClientRect();
              // Pointer targets: WCAG 2.2 minimum is 24 × 24 CSS px (inline text links are exempt).
              if ((r.width * zoom < 23.5 || r.height * zoom < 23.5) && !(el.tagName === "A" && getComputedStyle(el).display === "inline") && el.type !== "checkbox" && el.type !== "radio")
                issues.push(`small target ${Math.round(r.width * zoom)}×${Math.round(r.height * zoom)} “${name(el)}”`);
              // Controls in a sideways-scrolling strip are reachable by scrolling.
              const scroller = (() => { for (let p = el.parentElement; p; p = p.parentElement) { const o = getComputedStyle(p).overflowX; if ((o === "auto" || o === "scroll") && p.scrollWidth > p.clientWidth) return true; } return false; })();
              if (!scroller && (r.right * zoom > innerWidth + 1 || r.left < -1)) issues.push(`control outside the window “${name(el)}”`);
            }
            for (const el of document.querySelectorAll("button, label, h1, h2, h3, strong, .option-text, .chip, small, p")) {
              if (!visible(el)) continue;
              const s = getComputedStyle(el);
              const clips = s.overflow !== "visible" || s.textOverflow === "ellipsis";
              if (clips && el.scrollWidth > el.clientWidth + 2 && s.textOverflow !== "ellipsis") issues.push(`clipped text “${name(el)}”`);
            }
            return [...new Set(issues)];
          });
          for (const issue of found) problems.push(`${label}: ${issue}`);
          if (name === "about") await page.getByRole("button", { name: "Close About" }).click();
        }
        for (const e of errors) problems.push(`${sizeName}-${theme}-${scale}x: page error on ${e}`);
        await context.close();
      }
} finally {
  await browser.close();
  server.close();
}
await writeFile(resolve(out, "problems.txt"), problems.join("\n") + "\n");
console.log(`${problems.length} layout findings; screenshots and problems.txt in the output folder.`);
