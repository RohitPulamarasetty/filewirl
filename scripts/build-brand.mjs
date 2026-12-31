#!/usr/bin/env node
// SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
// SPDX-License-Identifier: Apache-2.0
// Draws every logo and icon file from the shapes below. On macOS:
//
//   node scripts/build-brand.mjs
//
// The mark is a page with a turned corner, circled by one orbit, on a tile in the
// Filewirl accent. Small sizes have their own drawing: fewer, heavier shapes, so
// the page and the orbit still read at 16 pixels.
import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium } from "../website/node_modules/playwright/index.mjs";

const root = resolve(import.meta.dirname, "..");
const brand = join(root, "assets/brand"), web = join(root, "website/assets"), tauri = join(root, "apps/studio/src-tauri");

const TOP = "#6f7cff", BOTTOM = "#3a45c4", PAPER = "#ffffff", FOLD = "#bfc5ff", LINE = "#4c58da";

/** The drawing on a 1024 square. `v` holds what differs between sizes. */
function art(v) {
  const { x, y, w, h, r, fold, ring, gap, rx, ry, cy, tilt, lines } = v;
  const right = x + w, bottom = y + h;
  const page = `M${x + r} ${y}H${right - fold}L${right} ${y + fold}V${bottom - r}a${r} ${r} 0 0 1-${r} ${r}H${x + r}a${r} ${r} 0 0 1-${r}-${r}V${y + r}a${r} ${r} 0 0 1 ${r}-${r}Z`;
  const turned = `M${right - fold} ${y}V${y + fold - r / 2}a${r / 2} ${r / 2} 0 0 0 ${r / 2} ${r / 2}H${right}Z`;
  const half = (sweep) => `M${512 - rx} ${cy}A${rx} ${ry} 0 0 ${sweep} ${512 + rx} ${cy}`;
  const turn = `rotate(${tilt} 512 ${cy})`;
  return [
    // Behind the page, then the page, then the half that passes in front of it.
    // A gap is cut around that half, so white never touches white.
    `<mask id="gap" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024"><rect width="1024" height="1024" fill="white"/><path d="${half(0)}" transform="${turn}" fill="none" stroke="black" stroke-width="${ring + 2 * gap}"/></mask><g mask="url(#gap)">`,
    `<path d="${half(1)}" transform="${turn}" fill="none" stroke="${PAPER}" stroke-width="${ring}" stroke-linecap="round"/>`,
    `<path d="${page}" fill="${PAPER}"/>`,
    `<path d="${turned}" fill="${FOLD}"/>`,
    ...lines.map(([ly, lw, lh]) => `<rect x="${x + (w - lw) / 2}" y="${ly}" width="${lw}" height="${lh}" rx="${lh / 2}" fill="${LINE}"/>`),
    "</g>",
    `<path d="${half(0)}" transform="${turn}" fill="none" stroke="${PAPER}" stroke-width="${ring}" stroke-linecap="round"/>`,
  ].join("");
}

const VARIANTS = {
  large: { x: 310, y: 176, w: 404, h: 640, r: 56, fold: 140, ring: 62, gap: 30, rx: 390, ry: 150, cy: 590, tilt: -18, lines: [[356, 236, 46], [450, 236, 46]] },
  medium: { x: 292, y: 160, w: 440, h: 670, r: 56, fold: 168, ring: 88, gap: 40, rx: 396, ry: 150, cy: 604, tilt: -18, lines: [[378, 270, 72]] },
  small: { x: 272, y: 128, w: 480, h: 768, r: 48, fold: 208, ring: 116, gap: 52, rx: 404, ry: 140, cy: 612, tilt: -18, lines: [] },
};
const variantFor = (size) => (size <= 24 ? "small" : size <= 48 ? "medium" : "large");

/** `inset` is the empty margin around the tile and `radius` its corner, out of 1024. */
function svg(variant, { inset = 0, radius = 224 } = {}) {
  const side = 1024 - 2 * inset, scale = side / 1024;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024"><defs><linearGradient id="tile" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="1024"><stop offset="0" stop-color="${TOP}"/><stop offset="1" stop-color="${BOTTOM}"/></linearGradient></defs><g transform="translate(${inset} ${inset}) scale(${scale})"><rect width="1024" height="1024" rx="${radius}" fill="url(#tile)"/>${art(VARIANTS[variant])}</g></svg>`;
}

/** One white shape on nothing, for the macOS menu bar, which colours it itself. */
function template() {
  const v = VARIANTS.medium;
  const turn = `rotate(${v.tilt} 512 ${v.cy})`;
  const half = (sweep) => `M${512 - v.rx} ${v.cy}A${v.rx} ${v.ry} 0 0 ${sweep} ${512 + v.rx} ${v.cy}`;
  const stroke = (sweep, colour, width, cap = "round") => `<path d="${half(sweep)}" transform="${turn}" fill="none" stroke="${colour}" stroke-width="${width}" stroke-linecap="${cap}"/>`;
  const shape = art(v).match(/<path d="M[^"]+Z" fill="#ffffff"\/>/)[0];
  const lines = v.lines.map(([ly, lw, lh]) => `<rect x="${v.x + (v.w - lw) / 2}" y="${ly}" width="${lw}" height="${lh}" rx="${lh / 2}" fill="black"/>`).join("");
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="80 80 864 864" width="1024" height="1024"><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024">${stroke(1, "white", v.ring)}${shape}${lines}${stroke(0, "black", v.ring + 2 * v.gap, "butt")}${stroke(0, "white", v.ring)}</mask><rect width="1024" height="1024" fill="white" mask="url(#m)"/></svg>`;
}

const browser = await chromium.launch();
const page = await browser.newPage();

/** A transparent PNG of one drawing. */
async function png(drawing, size) {
  await page.setViewportSize({ width: size, height: size });
  await page.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block;width:${size}px;height:${size}px}</style>${drawing}`);
  return page.screenshot({ omitBackground: true });
}

/** An .ico holding a PNG per size. */
async function ico(sizes, options) {
  const images = [];
  for (const size of sizes) images.push(await png(svg(variantFor(size), options), size));
  const head = Buffer.alloc(6 + 16 * sizes.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(sizes.length, 4);
  let offset = head.length;
  images.forEach((image, i) => {
    const at = 6 + 16 * i;
    head.writeUInt8(sizes[i] % 256, at);
    head.writeUInt8(sizes[i] % 256, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(image.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += image.length;
  });
  return Buffer.concat([head, ...images]);
}

const save = async (file, data) => writeFile(file, await data);
const temporary = await mkdtemp(join(tmpdir(), "filewirl-brand-"));
try {
  // Vector masters.
  await save(join(brand, "filewirl.svg"), svg("large") + "\n");
  await save(join(brand, "filewirl-small.svg"), svg("small") + "\n");

  // The app: Studio, Wirl, the README and Linux desktops.
  await save(join(brand, "filewirl-192.png"), png(svg("large"), 192));
  await save(join(brand, "filewirl-512.png"), png(svg("large"), 512));
  for (const size of [32, 128, 256]) await save(join(tauri, `icons/${size}x${size}.png`), png(svg(variantFor(size)), size));
  await save(join(brand, "filewirl.ico"), ico([16, 20, 24, 32, 40, 48, 64, 128, 256]));
  await save(join(brand, "filewirl-template.png"), png(template(), 128));

  // macOS: the tile sits on Apple's icon grid, 824 of 1024, like its neighbours in the Dock.
  const iconset = join(temporary, "filewirl.iconset");
  await mkdir(iconset);
  for (const size of [16, 32, 128, 256, 512]) {
    for (const scale of [1, 2]) {
      // At 16 and 32 points the margin is given up for legibility.
      const options = size * scale <= 32 ? { inset: 32, radius: 224 } : { inset: 100, radius: 230 };
      await save(join(iconset, `icon_${size}x${size}${scale === 2 ? "@2x" : ""}.png`), png(svg(variantFor(size), options), size * scale));
    }
  }
  if (process.platform === "darwin") execFileSync("iconutil", ["-c", "icns", iconset, "-o", join(brand, "filewirl.icns")]);
  else console.warn("filewirl.icns was not rebuilt: that needs macOS.");

  // Website: pictures in pages keep the rounded tile; icons that a browser or phone
  // shapes itself are square to the edge.
  for (const size of [48, 96, 192, 512]) await save(join(web, `filewirl-${size}.png`), png(svg(variantFor(size)), size));
  const square = { radius: 0 };
  await save(join(web, "favicon-96.png"), png(svg("large"), 96));
  await save(join(web, "icon-192.png"), png(svg("large", square), 192));
  await save(join(web, "icon-512.png"), png(svg("large", square), 512));
  await save(join(web, "apple-touch-icon.png"), png(svg("large", square), 180));
  const favicon = await ico([16, 32, 48, 64, 128, 256]);
  await save(join(web, "filewirl.ico"), favicon);
  await save(join(root, "website/favicon.ico"), favicon);
  await save(join(root, "website/apple-touch-icon.png"), readFile(join(web, "apple-touch-icon.png")));

  // The header picture in the README carries the logo inside it.
  const header = join(brand, "readme-header.svg");
  const mark = (await readFile(join(brand, "filewirl-192.png"))).toString("base64");
  await save(header, (await readFile(header, "utf8")).replace(/data:image\/png;base64,[A-Za-z0-9+/=]+/, `data:image/png;base64,${mark}`));

  // A sheet of every size on a light and a dark ground, to look at.
  if (process.argv[2]) {
    const row = async (ground) => `<div style="background:${ground};display:flex;gap:24px;align-items:end;padding:24px">${(await Promise.all([16, 24, 32, 48, 64, 128, 256].map(async (size) => `<img width="${size}" height="${size}" src="data:image/png;base64,${(await png(svg(variantFor(size)), size)).toString("base64")}">`))).join("")}<img width="64" height="64" style="background:#333" src="data:image/png;base64,${(await png(template(), 64)).toString("base64")}"></div>`;
    const rows = (await row("#ffffff")) + (await row("#202124"));
    const zoom = (await Promise.all([16, 24, 32].map(async (size) => `<img width="${size * 8}" height="${size * 8}" style="image-rendering:pixelated" src="data:image/png;base64,${(await png(svg(variantFor(size)), size)).toString("base64")}">`))).join("");
    await page.setViewportSize({ width: 820, height: 620 });
    await page.setContent(`<body style="margin:0">${rows}<div style="display:flex;gap:24px;padding:24px">${zoom}</div>`);
    await writeFile(resolve(process.argv[2]), await page.screenshot({ fullPage: true }));
  }
} finally {
  await browser.close();
  await rm(temporary, { recursive: true, force: true });
}
