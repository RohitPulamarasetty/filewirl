// Website screenshots of Studio, light and dark, rendered from the built
// interface (apps/studio/dist) with sample data in place of the native side.
//
//   node scripts/capture-website-shots.mjs
//
// Writes website/assets/studio-*.webp. Run after `npm run build` in apps/studio.
import { createServer } from "node:http";
import { readFile, stat, rm } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { execFileSync } from "node:child_process";
import { chromium } from "../website/node_modules/playwright/index.mjs";
import { studioDoubles } from "./studio-doubles.mjs";
const root = resolve(import.meta.dirname, "..");
const web = resolve(root, "apps/studio/dist");
const assets = resolve(root, "website/assets");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  try {
    const path = resolve(web, "." + new URL(req.url, "http://localhost").pathname.replace(/^\/$/, "/index.html"));
    if (!path.startsWith(web + sep) || !types[extname(path)] || !(await stat(path)).isFile()) throw Error();
    res.writeHead(200, { "content-type": types[extname(path)] });
    res.end(await readFile(path));
  } catch {
    res.writeHead(404);
    res.end();
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const preview = "data:image/png;base64," + (await readFile(resolve(root, "website/samples/sample.png"))).toString("base64");
const shots = [
  // [name, steps]
  ["home", async () => {}],
  ["editor", async (page) => {
    await page.getByRole("button", { name: "Choose files", exact: true }).click();
    await page.keyboard.press("Control+k");
    const palette = page.getByRole("dialog", { name: "Search Filewirl" });
    const onHome = !(await palette.isVisible());
    const box = onHome ? page.getByRole("combobox", { name: "Find the right tool" }) : palette.getByRole("combobox");
    await box.fill("convert images");
    await page.keyboard.press("Enter");
  }],
];
const browser = await chromium.launch({ headless: true });
try {
  for (const theme of ["dark", "light"])
    for (const [name, steps] of shots) {
      const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, colorScheme: theme, reducedMotion: "reduce" });
      await context.addInitScript(studioDoubles, { preview });
      const page = await context.newPage();
      await page.goto(base);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await steps(page);
      await page.waitForTimeout(600);
      const png = resolve(assets, `.studio-${name}-${theme}.png`);
      await page.screenshot({ path: png });
      const webp = resolve(assets, `studio-${name}-${theme}.webp`);
      execFileSync("python3", ["-I", "-c", "import sys; from PIL import Image; Image.open(sys.argv[1]).convert('RGB').save(sys.argv[2], 'WEBP', quality=86, method=6)", png, webp]);
      await rm(png);
      await context.close();
      console.log(`Saved ${webp.slice(root.length + 1)}`);
    }
} finally {
  await browser.close();
  server.close();
}
