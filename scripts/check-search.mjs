// Search relevance contracts: realistic requests must find the right tool,
// with understood settings, offline and without exact tool names.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { searchTools, heicSearch, distance, highlight, highlightTerms } from "../apps/studio/src/search.ts";
import { corpus } from "./search-corpus.mjs";
import { heldout } from "./search-heldout.mjs";
import { heldoutFiles } from "./search-heldout-files.mjs";
import { heldoutRound5 } from "./search-heldout-round5.mjs";
import { syntheticCatalogue } from "./search-catalogue.mjs";
const root = resolve(import.meta.dirname, "..");
const registry = JSON.parse(await readFile(resolve(root, "apps/studio/src/toolRegistry.json"), "utf8"));
const top = (q, n = 1) => searchTools(q, registry).results.slice(0, n).map((r) => r.tool.id);
const first = (q) => searchTools(q, registry).results[0];
// A computer without a HEIC codec, until it is given one below.
heicSearch({ open: false, save: false });
const cases = [
  ["HEIC to JPG", null, /HEIC/],
  ["png to jpg", "convert", null, { format: "jpeg" }],
  ["avif to jpg", "convert", null, { format: "jpeg" }],
  ["csv to pdf", "sheet-convert", null, { format: "pdf" }],
  ["json to pdf", "sheet-convert", null, { format: "pdf" }],
  ["excel sheet to csv", "sheet-convert", null, { format: "csv" }],
  ["xlsm to csv", "sheet-convert", null, { format: "csv" }],
  ["pptm to pdf", "slides-convert", null, { format: "pdf" }],
  ["mp4 to jpg", "video-frames"],
  ["avi to png", "video-frames"],
  ["jxl to png", "convert", null, { format: "png" }],
  ["jpeg2000 to jpg", "convert", null, { format: "jpeg" }],
  ["j2k to png", "convert", null, { format: "png" }],
  ["png to avif", "convert", null, { format: "avif" }],
  ["png to jpeg xl", "convert", null, { format: "jxl" }],
  ["photos to jxl", "convert", null, { format: "jxl" }],
  ["jpeg 2000 to png", "convert", null, { format: "png" }],
  ["convert webp into png", "convert", null, { format: "png" }],
  ["jpg to pdf", "images-pdf"],
  ["combine photos into pdf", "images-pdf"],
  ["make photo smaller", ["compress", "resize"]],
  ["compress below 100 KB", "compress", null, { targetKB: 100 }],
  ["under 2mb", "compress", null, { targetKB: 2000 }],
  ["remove GPS information", "metadata"],
  ["remove location from photo", "metadata"],
  ["make background transparent", null, /Background removal/],
  ["extract sound from mp4", "video-audio"],
  ["remove pages 3 to 5", "pdf-organize"],
  ["stitch photos side by side", "combine"],
  ["collage", "combine"],
  ["contact sheet", "combine"],
  ["blur faces", "redact"],
  ["pixelate number plate", "redact"],
  ["compres", "compress"],
  ["rezise", "resize"],
  ["watermrk", "watermark"],
  ["wat", "watermark"],
  ["favicon", "icons"],
  ["password protect pdf", "pdf-protect"],
  ["merge pdfs", "pdf-merge"],
  ["split pdf", "pdf-split"],
  ["split image into tiles", "split"],
  ["cut photo into 9 squares", "split"],
  ["instagram grid", "split"],
  ["slice image", "split"],
  ["sha256", "checksum"],
  ["resize to 50%", "resize", null, { percent: 50 }],
  ["1080 px wide", "resize", null, { width: 1080 }],
  ["gif frames", "animation"],
  ["black and white", "adjust"],
  ["png to ico", ["convert", "icons"]],
];
let failures = 0;
for (const [query, expected, notice, params] of cases) {
  const outcome = searchTools(query, registry);
  try {
    if (expected) {
      const want = [expected].flat();
      assert.deepEqual(top(query, want.length).sort(), [...want].sort(), `${query}: ${top(query, 4)}`);
    }
    if (notice) assert.match(outcome.notice ?? "", notice, `${query}: notice`);
    if (params) assert.deepEqual(first(query).params, params, `${query}: params`);
  } catch (e) {
    failures++;
    console.error("✗", e.message);
  }
}
// One evaluator for every request set. A case passes when its intended tool
// leads (or, with `within`, appears early enough), its settings are understood,
// and an unsupported request is explained instead of mismatched.
function evaluate(set, tools) {
  const m = { cases: set.length, ranked: 0, top1: 0, top3: 0, incorrect: 0, unsupported: 0, recognised: 0, withParams: 0, paramsRight: 0, failures: [], times: [] };
  for (const c of set) {
    const started = performance.now();
    const outcome = searchTools(c.q, tools);
    m.times.push(performance.now() - started);
    const ids = outcome.results.map((r) => r.tool.id);
    const problems = [];
    if (c.top) {
      m.ranked++;
      const want = [c.top].flat();
      const head = ids.slice(0, Math.max(c.within ?? 1, c.any ? 1 : want.length));
      if (want.includes(ids[0])) m.top1++;
      if (want.some((w) => ids.slice(0, 3).includes(w))) m.top3++;
      const ok = c.any ? want.some((w) => head.includes(w)) : want.every((w) => head.includes(w));
      if (!ok) problems.push(`got ${ids.slice(0, 4).join(", ") || "nothing"}`);
      // A confident first result that is not any intended tool misleads.
      if (ids[0] && !want.includes(ids[0]) && outcome.confidence === "high") m.incorrect++;
    }
    if (c.params) {
      m.withParams++;
      const got = outcome.results.find((r) => r.tool.id === [c.top].flat()[0])?.params;
      if (JSON.stringify(got) === JSON.stringify(c.params)) m.paramsRight++;
      else problems.push(`params ${JSON.stringify(got)}`);
    }
    if (c.notice || c.none) {
      m.unsupported++;
      const explained = c.notice ? c.notice.test(outcome.notice ?? "") : true;
      const quiet = c.none ? ids.length === 0 : true;
      if (explained && quiet) m.recognised++;
      else problems.push(`notice "${outcome.notice ?? ""}", tools ${ids.slice(0, 3).join(", ") || "none"}`);
      if (c.none && ids.length && outcome.confidence !== "low") m.incorrect++;
    }
    if (!c.notice && !c.none && outcome.notice) problems.push(`unexpected notice "${outcome.notice}"`);
    if (problems.length) m.failures.push(`${c.q}: ${problems.join("; ")}`);
  }
  const sorted = [...m.times].sort((a, b) => a - b);
  m.p50 = sorted[Math.floor(sorted.length / 2)];
  m.p95 = sorted[Math.floor(sorted.length * 0.95)];
  return m;
}
const pct = (a, b) => (b ? `${((100 * a) / b).toFixed(1)}%` : "n/a");
const report = (name, m) =>
  console.log(
    `${name}: ${m.cases} requests · top-1 ${m.top1}/${m.ranked} (${pct(m.top1, m.ranked)}) · top-3 ${m.top3}/${m.ranked} (${pct(m.top3, m.ranked)}) · ` +
      `confidently wrong ${m.incorrect} · unsupported recognised ${m.recognised}/${m.unsupported} (${pct(m.recognised, m.unsupported)}) · ` +
      `settings ${m.paramsRight}/${m.withParams} (${pct(m.paramsRight, m.withParams)}) · p50 ${m.p50.toFixed(2)} ms, p95 ${m.p95.toFixed(2)} ms`,
  );

// Corpus: realistic, messy and unsupported requests that search was built
// against. Every case must pass.
heicSearch({ open: true, save: true });
const tuned = evaluate(corpus, registry);
report("Corpus", tuned);
for (const f of tuned.failures) {
  failures++;
  console.error("✗", f);
}
// Held-out: wording nobody tuned for. Misses are reported, not fixed here;
// minimum rates catch a real regression without inviting overfitting.
const unseen = evaluate(heldout, registry);
report("Held-out", unseen);
for (const f of unseen.failures) console.log("  · miss:", f);
// Floors sit just under the first measurement of this round (top-1 75.0%,
// top-3 82.1%, 3 confidently wrong, 90.9% unsupported recognised) so they
// catch regressions; raising them needs a new unseen round, not tuning.
assert.ok(unseen.top1 / unseen.ranked >= 0.7, "held-out top-1 fell below 70%");
assert.ok(unseen.top3 / unseen.ranked >= 0.78, "held-out top-3 fell below 78%");
assert.ok(unseen.recognised / unseen.unsupported >= 0.8, "held-out unsupported recognition fell below 80%");
assert.ok(unseen.incorrect <= Math.ceil(unseen.cases * 0.06), "held-out confidently wrong results rose above 6%");

// Held-out file requests (documents, sheets, data, archives, media, utilities).
const unseenFiles = evaluate(heldoutFiles, registry);
report("Held-out files", unseenFiles);
for (const f of unseenFiles.failures) console.log("  · miss:", f);
// First measurement of this round (before any tuning): top-1 83.3%, top-3
// 91.7%, 4 confidently wrong, 60% unsupported recognised. Floors sit just under.
assert.ok(unseenFiles.top1 / unseenFiles.ranked >= 0.8, "held-out files top-1 fell below 80%");
assert.ok(unseenFiles.top3 / unseenFiles.ranked >= 0.88, "held-out files top-3 fell below 88%");
assert.ok(unseenFiles.recognised / unseenFiles.unsupported >= 0.6, "held-out files unsupported recognition fell below 60%");
assert.ok(unseenFiles.incorrect <= 5, "held-out files confidently wrong results rose above 5");

// Held-out everyday requests: broken English, typos and words run together.
const everyday = evaluate(heldoutRound5, registry);
report("Held-out round 5", everyday);
for (const f of everyday.failures) console.log("  · miss:", f);
// First measurement of this round: top-1 82.1%, top-3 91.1%, 6 confidently
// wrong, all unsupported recognised. Floors sit just under.
assert.ok(everyday.top1 / everyday.ranked >= 0.8, "round 5 top-1 fell below 80%");
assert.ok(everyday.top3 / everyday.ranked >= 0.9, "round 5 top-3 fell below 90%");
assert.ok(everyday.recognised === everyday.unsupported, "round 5 listed tools for a request Filewirl can't do");
assert.ok(everyday.incorrect <= 6, "round 5 confidently wrong results rose above 6");

// A larger catalogue of genuinely different capabilities (audio, video,
// archives, documents, data, fonts and more, each with its own verbs and
// formats) must keep search fast and must not bury today's tools.
const big = [...registry, ...syntheticCatalogue(5000)];
const scaled = evaluate(corpus, big);
report(`Corpus over ${big.length} tools`, scaled);
assert.ok(scaled.p95 < 60, `search over ${big.length} tools took ${scaled.p95.toFixed(1)} ms at p95`);
assert.ok(scaled.top3 / scaled.ranked >= 0.9, `today's tools left the top 3 too often in a large catalogue: ${pct(scaled.top3, scaled.ranked)}`);
// Highlighting marks the words that matched, including plurals and prefixes.
assert.deepEqual(highlight("Compress images", highlightTerms("compres")).filter((p) => p.hit).map((p) => p.text), ["Compress"], "a misspelt word marks the word it was read as");
assert.deepEqual(highlight("Merge PDFs", highlightTerms("merge pdf")).filter((p) => p.hit).map((p) => p.text), ["Merge", "PDF"]);
assert.equal(distance("compres", "compress"), 1);
assert.equal(distance("wtaermark", "watermark"), 1);
// Empty searches list everything; nonsense lists nothing.
assert.equal(searchTools("", registry).results.length, registry.length);
assert.equal(searchTools("zzqxv", registry).results.length, 0);
// HEIC needs the computer's codec: where it is missing, search says which one.
heicSearch({ open: false, save: false });
assert.match(searchTools("HEIC to JPG", registry).notice ?? "", /Opening HEIC photos needs a codec.*Microsoft.*libheif/);
assert.match(searchTools("png to heic", registry).notice ?? "", /Saving HEIC photos needs a codec/);
heicSearch({ open: true, save: true });
assert.equal(searchTools("HEIC to JPG", registry).notice, undefined);
assert.deepEqual(first("HEIC to JPG").params, { format: "jpeg" });
assert.equal(first("heic photos to pdf").tool.id, "images-pdf");
assert.equal(searchTools("png to heic", registry).notice, undefined);
assert.deepEqual(first("png to heic").params, { format: "heic" });
assert.deepEqual(first("jpg to heif").params, { format: "heic" });
// Selected files: tools that open them rank first and others say they don't.
{
  const withPdf = searchTools("compress", registry, [], [], ["pdf"]).results;
  assert.equal(withPdf[0].tool.id, "pdf-compress");
  assert.equal(withPdf.find((r) => r.tool.id === "compress").compatible, false);
  const withPng = searchTools("compress", registry, [], [], ["png"]).results;
  assert.equal(withPng[0].tool.id, "compress");
  assert.equal(withPng[0].compatible, true);
  assert.equal(searchTools("compress", registry).results[0].compatible, undefined);
  // Selected pictures do not turn a request for data files into a picture tool.
  assert.equal(searchTools("convert data files", registry, [], [], ["png"]).results[0].tool.id, "data-convert");
}
if (failures) process.exit(1);
console.log(`${cases.length} search relevance checks passed.`);
