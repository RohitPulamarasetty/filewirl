// Independent decoder check for GIF fixtures. Writes only exclusive new PNGs
// through the tested CLI in the explicitly supplied fixture directory.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, readdir } from "node:fs/promises";
import { resolve } from "node:path";
import { execFileSync } from "node:child_process";
import { chromium } from "../website/node_modules/playwright/index.mjs";
const [engineArg, directoryArg] = process.argv.slice(2);
assert(
  engineArg && directoryArg,
  "Usage: node scripts/check-animation-decoder.mjs ENGINE FIXTURE_DIRECTORY",
);
const engine = resolve(engineArg),
  directory = resolve(directoryArg);
const server = createServer((request, response) =>
  response.end("<!doctype html><title>Local GIF decoder check</title>"),
);
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
let browser,
  checked = 0;
try {
  browser = await chromium.launch({ headless: true });
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  for (const name of (await readdir(directory)).filter((name) =>
    name.endsWith(".gif"),
  )) {
    const input = resolve(directory, name),
      before = await readFile(input);
    const info = JSON.parse(
      execFileSync(engine, ["animation-info", input], { encoding: "utf8" }),
    );
    assert(info.frames.length > 1);
    const group = JSON.parse(
      execFileSync(engine, ["extract-frames", input], { encoding: "utf8" }),
    );
    const manifestBytes = await readFile(resolve(group.output, "frames.json"));
    const manifest = JSON.parse(manifestBytes);
    assert.equal(manifest.frames.length, info.frames.length);
    assert.equal(manifest.loop_count, info.loop_count);
    assert.equal(manifest.duration_ms, info.duration_ms);
    assert.equal(manifest.canvas_policy, "transparent_web");
    let groupBytes = manifestBytes.length;
    for (let index = 0; index < info.frames.length; index++) {
      const result = JSON.parse(
        execFileSync(
          engine,
          ["extract-frame", input, "--frame", String(index + 1)],
          { encoding: "utf8" },
        ),
      );
      const png = await readFile(result.output);
      assert.equal(result.bytes, png.length);
      const record = manifest.frames[index];
      assert.equal(record.index, index);
      assert.equal(record.delay_ms, info.frames[index].delay_ms);
      assert.equal(
        record.file,
        `frame-${String(index + 1).padStart(3, "0")}.png`,
      );
      const grouped = await readFile(resolve(group.output, record.file));
      assert.deepEqual(
        grouped,
        png,
        "Grouped frame matches the independently checked selected frame byte-for-byte",
      );
      assert.equal(record.bytes, grouped.length);
      groupBytes += grouped.length;
      const difference = await page.evaluate(
        async ({ gif, png, index }) => {
          const decoder = new ImageDecoder({
            data: Uint8Array.from(gif),
            type: "image/gif",
          });
          await decoder.tracks.ready;
          const { image } = await decoder.decode({ frameIndex: index });
          const expected = new OffscreenCanvas(
              image.displayWidth,
              image.displayHeight,
            ),
            ec = expected.getContext("2d");
          ec.drawImage(image, 0, 0);
          const actual = await createImageBitmap(
            new Blob([Uint8Array.from(png)], { type: "image/png" }),
          );
          const canvas = new OffscreenCanvas(actual.width, actual.height),
            ac = canvas.getContext("2d");
          ac.drawImage(actual, 0, 0);
          let error =
            actual.width !== image.displayWidth ||
            actual.height !== image.displayHeight
              ? "dimensions"
              : null;
          if (!error) {
            const a = ac.getImageData(0, 0, actual.width, actual.height).data,
              b = ec.getImageData(0, 0, actual.width, actual.height).data;
            for (let i = 0; i < a.length; i += 4) {
              if (
                a[i + 3] !== b[i + 3] ||
                (a[i + 3] > 0 &&
                  (a[i] !== b[i] ||
                    a[i + 1] !== b[i + 1] ||
                    a[i + 2] !== b[i + 2]))
              ) {
                error = {
                  pixel: i / 4,
                  actual: Array.from(a.slice(i, i + 4)),
                  expected: Array.from(b.slice(i, i + 4)),
                };
                break;
              }
            }
          }
          image.close();
          actual.close();
          decoder.close();
          return error;
        },
        { gif: Array.from(before), png: Array.from(png), index },
      );
      assert.equal(
        difference,
        null,
        `${name}, frame ${index + 1}: ${JSON.stringify(difference)}`,
      );
      checked++;
    }
    assert.equal(group.bytes, groupBytes);
    assert.equal(group.frames, info.frames.length);
    assert.equal((await readdir(group.output)).length, info.frames.length + 1);
    assert.deepEqual(await readFile(input), before, "Original GIF unchanged");
  }
  assert(checked > 0, "No animation fixtures checked");
  console.log(
    `Independent Chromium GIF decoder: ${checked} exact composited frames, grouped PNG/manifest bytes, raw timings, dimensions and unchanged sources passed.`,
  );
} finally {
  await browser?.close();
  await new Promise((resolve) => server.close(resolve));
}
