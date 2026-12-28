// The Copy button on /download must count every press. Its label goes back from "Copied" to
// "Copy" on a timer, and Safari drops a click when the pressed text was replaced before release.
//
//   BROWSER=webkit node scripts/copy-check.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import * as playwright from "playwright";
import { serveBuild } from "./site-server.mjs";

const name = process.env.BROWSER || "chromium";
const web = resolve(import.meta.dirname, "..");
const temp = await mkdtemp(join(tmpdir(), "filewirl-copy-"));
const dist = join(temp, "site");
execFileSync(process.execPath, [join(web, "scripts/prepare-site.mjs"), dist], { env: { ...process.env, VERCEL_ENV: "production", GA_MEASUREMENT_ID: "" }, stdio: "pipe" });
const site = await serveBuild(dist, web);
const browser = await playwright[name].launch();
try {
  const page = await browser.newPage();
  await page.addInitScript(() => {
    window.copies = 0;
    Object.defineProperty(navigator, "clipboard", { value: { writeText: async () => void window.copies++ } });
  });
  await page.goto(`${site.base}/download#macos`);
  await page.locator(".quick-install summary").click();
  const copy = page.locator(".quick-command button");
  const label = (text) => page.waitForFunction((t) => document.querySelector(".quick-command button").textContent === t, text);
  await copy.click();
  await label("Copied");
  // Press while it says "Copied", let go once it says "Copy".
  const box = await copy.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await label("Copy");
  await page.mouse.up();
  await label("Copied");
  assert.equal(await page.evaluate(() => window.copies), 2);
  // A second press starts the two seconds again.
  await page.waitForTimeout(1200);
  await copy.click();
  await page.waitForTimeout(1200);
  assert.equal(await copy.textContent(), "Copied", "the first press's timer cleared the second one's answer");
  console.log(`✓ Copy counts every press in ${name}`);
} finally {
  await browser.close();
  site.close();
  await rm(temp, { recursive: true, force: true });
}
