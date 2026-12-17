// The page editor's model: what reaches the engine for placements, redaction
// areas and form changes.
import assert from "node:assert/strict";
import { changedValues, clampRect, pagesFor, placeAction, redactAreas, startValue } from "../apps/studio/src/pdfEdit.ts";

const mark = (kind, extra = {}) => ({ key: 1, kind, page: 2, scope: "page", range: "", rect: { x: 0.1, y: 0.2, width: 0.3, height: 0.05 }, picture: "", removeWhite: false, recolour: false, color: "#102030", text: "", size: 0, opacity: 1, ...extra });

assert.deepEqual(pagesFor(mark("text", { scope: "all" }), 3), [1, 2, 3]);
assert.deepEqual(pagesFor(mark("text", { scope: "range", range: "3, 1-2" }), 5), [1, 2, 3]);
assert.equal(typeof pagesFor(mark("text", { scope: "range", range: "9" }), 5), "string");

// One picture on many pages is sent once; the engine gets an index, not a path.
const signature = mark("signature", { scope: "all", picture: "data:image/png;base64,QUJD", recolour: true });
const placed = placeAction([signature, mark("initials", { picture: signature.picture })], 3);
assert.deepEqual(placed.pictures, ["QUJD"]);
assert.equal(placed.action.items.length, 4);
assert.deepEqual(placed.action.items[0].source, { path: "0" });
assert.deepEqual(placed.action.items[0].ink, [16, 32, 48]);
assert.equal("ink" in placed.action.items[3], false);
assert.deepEqual(placeAction([mark("highlight")], 3).action.items[0].rects, [{ x: 0.1, y: 0.2, width: 0.3, height: 0.05 }]);
assert.equal(placeAction([mark("note", { text: "check" })], 3).action.items[0].contents, "check");
assert.equal(typeof placeAction([mark("note")], 3), "string");
assert.equal(typeof placeAction([], 3), "string");
assert.equal(typeof placeAction([mark("rectangle", { scope: "all" })], 501), "string");

assert.equal(redactAreas([{ key: 1, page: 1, scope: "all", range: "", rect: { x: 0, y: 0, width: 1, height: 1 } }], 4).length, 4);
assert.equal(typeof redactAreas([], 4), "string");
const inside = clampRect({ x: 0.95, y: -1, width: 0.2, height: 0 });
assert.ok(inside.x + inside.width <= 1 && inside.y === 0 && inside.height > 0);

const field = (name, kind, value, extra = {}) => ({ name, kind, value, options: [], read_only: false, required: false, multiline: false, editable: false, multi_select: false, max_length: null, widgets: [], ...extra });
const fields = [field("name", "text", "Ada"), field("agree", "checkbox", false), field("id", "text", "7", { read_only: true }), field("tags", "list", null, { multi_select: true }), field("sig", "signature", null)];
const values = Object.fromEntries(fields.map((f) => [f.name, startValue(f)]));
assert.deepEqual(changedValues(fields, values), {});
assert.deepEqual(changedValues(fields, { ...values, agree: true, id: "8", tags: ["a"] }), { agree: true, tags: ["a"] });
console.log("PDF editor model checks passed.");
