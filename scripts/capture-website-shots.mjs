// Website screenshots of Studio, light and dark, rendered from the built
// interface (apps/studio/dist) with sample data in place of the native side.
//
//   cd website && npm run shots          # builds Studio first, then captures
//   node scripts/capture-website-shots.mjs [--build] [--only home,editor] [--out DIR]
//
// Pictures of a version that is not published yet go in
// scripts/release_text/vX_Y_Z/website/assets/shots; the release puts them in place.
//
// Writes website/assets/shots/studio-<name>-<theme>[-1600|-960].webp and
// manifest.json. The Studio UI changes often; re-run this after it does and
// commit the result. The native side is simulated by scripts/studio-doubles.mjs,
// so these show the real interface, not real file processing.
import { createServer } from "node:http";
import { readFile, stat, rm, mkdir, writeFile } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { execFileSync } from "node:child_process";
import { webkit } from "../website/node_modules/playwright/index.mjs";
import { studioDoubles } from "./studio-doubles.mjs";
const root = resolve(import.meta.dirname, "..");
const studio = resolve(root, "apps/studio");
const web = resolve(process.env.FILEWIRL_STUDIO_WEB ?? resolve(studio, "dist"));
const args = process.argv.slice(2);
const shotsDir = resolve(root, args.includes("--out") ? args[args.indexOf("--out") + 1] : "website/assets/shots");
const only = args.includes("--only") ? args[args.indexOf("--only") + 1].split(",") : null;
// Never replace screenshots of the real app with simulated ones by accident.
const manifest = JSON.parse(await readFile(resolve(shotsDir, "manifest.json"), "utf8").catch(() => "{}"));
if (manifest.native && !args.includes("--replace-native"))
  throw new Error("The website holds native screenshots. Pass --replace-native to overwrite them.");
if (args.includes("--build") || !(await stat(web).catch(() => null))) {
  const npm = process.platform === "win32" ? "npm.cmd" : "npm";
  if (!(await stat(resolve(studio, "node_modules")).catch(() => null)))
    execFileSync(npm, ["ci", "--no-audit", "--no-fund"], { cwd: studio, stdio: "inherit" });
  execFileSync(npm, ["run", "build"], { cwd: studio, stdio: "inherit" });
}
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf", ".svg": "image/svg+xml", ".json": "application/json" };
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
// check-seo.mjs allows 175 kB a picture, so a detailed one is compressed a little more.
const encode = `
import os, sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
size = int(sys.argv[3])
if size != im.width:
    im = im.resize((size, round(im.height * size / im.width)), Image.LANCZOS)
for quality in range(86, 40, -4):
    im.save(sys.argv[2], "WEBP", quality=quality, method=6)
    if os.path.getsize(sys.argv[2]) <= 172_000:
        break
`;
const preview = "data:image/png;base64," + (await readFile(resolve(root, "website/samples/sample.png"))).toString("base64");
const finder = (page) => page.getByRole("combobox", { name: "Find the right tool" });
const shots = [
  { name: "home", title: "Home", steps: async () => {} },
  {
    name: "editor",
    title: "Convert images",
    steps: async (page) => {
      await page.getByRole("button", { name: "Choose files", exact: true }).click();
      await page.keyboard.press("Control+k");
      const palette = page.getByRole("dialog", { name: "Search Filewirl" });
      const onHome = !(await palette.isVisible());
      const box = onHome ? finder(page) : palette.getByRole("combobox");
      await box.fill("convert images");
      await page.keyboard.press("Enter");
    },
  },
  {
    name: "search",
    title: "Search",
    steps: async (page) => {
      // The command palette opens over a workspace, so choose files first.
      await page.getByRole("button", { name: "Choose files", exact: true }).click();
      await page.keyboard.press("Control+k");
      const palette = page.getByRole("dialog", { name: "Search Filewirl" });
      await palette.waitFor();
      await palette.getByRole("combobox").fill("png to jpg");
    },
  },
].filter((s) => !only || only.includes(s.name));
const width = 1540, height = 836, scale = 2;
const version = JSON.parse(await readFile(resolve(studio, "package.json"), "utf8")).version;
const pictures = [["earth.png", 1200, 1200], ["earth-wallpaper.png", 2560, 1440], ["earth-print.png", 3000, 3000]];
const toWebp = (png, out, size) =>
  execFileSync("python3", ["-I", "-c", encode, png, out, String(size)]);
await mkdir(shotsDir, { recursive: true });
const browser = await webkit.launch();
const written = [];
try {
  for (const theme of ["dark", "light"])
    for (const shot of shots) {
      const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: scale, colorScheme: theme, reducedMotion: "reduce" });
      await context.addInitScript(studioDoubles, { preview, version, pictures });
      const page = await context.newPage();
      await page.goto(base);
      await page.getByRole("heading", { name: "What would you like to do?" }).waitFor();
      await shot.steps(page);
      await page.waitForTimeout(700);
      const png = resolve(shotsDir, `.studio-${shot.name}-${theme}.png`);
      await page.screenshot({ path: png });
      for (const [suffix, size] of [["", width * scale], ["-1600", 1600], ["-960", 960]]) {
        const file = `studio-${shot.name}-${theme}${suffix}.webp`;
        toWebp(png, resolve(shotsDir, file), size);
        written.push(file);
        console.log(`Saved ${file}`);
      }
      await rm(png);
      await context.close();
    }
} finally {
  await browser.close();
  server.close();
}
const sha = (() => { try { return execFileSync("git", ["rev-parse", "--short", "HEAD"], { cwd: root }).toString().trim(); } catch { return null; } })();
if (!only)
  await writeFile(
    resolve(shotsDir, "manifest.json"),
    JSON.stringify(
      {
        schema: 1,
        what: "Screenshots of the real Filewirl Studio interface (apps/studio, built from source), rendered in a browser. The native side is simulated with sample files, so file names, sizes and results are illustrative, not output of the installed app.",
        studioVersion: version,
        sourceCommit: sha,
        captured: new Date().toISOString().slice(0, 10),
        viewport: { width, height, deviceScaleFactor: scale },
        themes: ["light", "dark"],
        regenerate: "cd website && npm run shots",
        shots: shots.map((s) => ({ name: s.name, title: s.title, files: written.filter((f) => f.startsWith(`studio-${s.name}-`)) })),
      },
      null,
      2,
    ) + "\n",
  );
