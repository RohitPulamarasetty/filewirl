// Edge cases of Studio's PDF page model. Runs with Node's built-in TypeScript support.
import assert from "node:assert/strict";
import { blankPage, moveKeys, pagesOf, paperName, parseRanges, rangeKeys, shown, splitParts, toBlanks, toRuns } from "../apps/studio/src/pdfPages.ts";

const doc = (id, pages) => ({ id, name: `${id}.pdf`, info: { pages, sizes: Array.from({ length: pages }, (_, i) => [595, 842, i === 2 ? 90 : 0]) } });
const a = pagesOf(doc("a", 5));
const b = pagesOf(doc("b", 2));

// Consecutive pages with the same rotation collapse; anything else starts a run.
assert.deepEqual(toRuns([...a.slice(0, 3), ...b, a[4]]), [
  { document: "a", first: 1, last: 3, rotate: 0 },
  { document: "b", first: 1, last: 2, rotate: 0 },
  { document: "a", first: 5, last: 5, rotate: 0 },
]);
assert.deepEqual(toRuns([a[1], a[0]]).length, 2, "reversed pages are separate runs");
assert.deepEqual(toRuns([a[0], { ...a[1], rotate: 90 }, a[2]]).length, 3);
assert.deepEqual(toRuns([a[0], a[0]]).length, 2, "repeated pages are kept");
assert.deepEqual(toRuns([]), []);
assert(new Set([...a, ...pagesOf(doc("a", 5))].map((p) => p.key)).size === 10, "keys stay unique");

// Rotation already in the file plus added rotation decides the shown shape.
assert.deepEqual(shown(a[2]), { width: 842, height: 595, turn: 90 });
assert.deepEqual(shown({ ...a[2], rotate: 90 }), { width: 595, height: 842, turn: 180 });

assert.deepEqual(parseRanges("1-3, 5 8-", 9), [[1, 3], [5, 5], [8, 9]]);
assert.deepEqual(parseRanges("-2", 9), [[1, 2]]);
assert.deepEqual(parseRanges("2–4", 9), [[2, 4]]);
for (const bad of ["", "0", "3-1", "10", "a", "1-x", "-"]) assert.equal(typeof parseRanges(bad, 9), "string", bad);

assert.deepEqual(splitParts("chunks", 5, 2, []), [[1, 2], [3, 4], [5, 5]]);
assert.equal(splitParts("every", 3, 1, []).length, 3);
assert.deepEqual(splitParts("ranges", 9, 1, [[2, 3]]), [[2, 3]]);
assert.deepEqual(splitParts("bookmarks", 9, 1, [], [["One", 3], ["Two", 5]]), [[1, 2], [3, 4], [5, 9]]);
assert.deepEqual(splitParts("bookmarks", 9, 1, []), []);
// Added blank pages take the shown size of their neighbour and leave the runs alone.
const empty = blankPage(a[2]);
assert.deepEqual([empty.width, empty.height], [842, 595]);
assert.equal(toRuns([a[0], empty, a[1]]).length, 1);
assert.deepEqual(toBlanks([a[0], empty, a[1], { ...empty, rotate: 90 }]), [{ at: 1, width: 842, height: 595 }, { at: 3, width: 595, height: 842 }]);

assert.equal(paperName(842, 595), "A4");
assert.equal(paperName(612, 792), "Letter");
assert.equal(paperName(300, 400), "106 × 141 mm");
const keys = (list) => list.map((p) => p.page);
// Selected pages move together, keeping their order, to the drop position.
assert.deepEqual(keys(moveKeys(a, [a[3].key, a[0].key], 1)), [2, 1, 4, 3, 5]);
assert.deepEqual(keys(moveKeys(a, [a[0].key], 99)), [2, 3, 4, 5, 1]);
assert.deepEqual(keys(moveKeys(a, [a[4].key], -3)), [5, 1, 2, 3, 4]);
assert.deepEqual(keys(moveKeys(a, [], 2)), [1, 2, 3, 4, 5]);
assert.deepEqual(rangeKeys(a, a[3].key, a[1].key), [a[1].key, a[2].key, a[3].key]);
assert.deepEqual(rangeKeys(a, "missing", a[1].key), [a[1].key]);
console.log("✓ PDF page model: runs, rotation, ranges, split parts, moves, selection and paper names");
