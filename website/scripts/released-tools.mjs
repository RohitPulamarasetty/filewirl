// The app's registry minus tools no published release has yet. upcoming-tools.json
// names them by the version that ships them; downloads.json says what is published.
import { readFile } from "node:fs/promises";
import { join } from "node:path";

const parts = (v) => v.split(".").map(Number);
const older = (a, b) => {
  const [x, y] = [parts(a), parts(b)];
  const i = x.findIndex((n, k) => n !== y[k]);
  return i >= 0 && x[i] < y[i];
};

export async function releasedTools(root) {
  const json = async (file) => JSON.parse(await readFile(join(root, file), "utf8"));
  const registry = await json("apps/studio/src/toolRegistry.json");
  const upcoming = await json("website/upcoming-tools.json");
  const published = (await json("website/downloads.json")).platforms[0].artifacts[0].version;
  const hidden = new Set(Object.entries(upcoming).filter(([v]) => older(published, v)).flatMap(([, ids]) => ids));
  return registry.filter((t) => !hidden.has(t.id));
}
