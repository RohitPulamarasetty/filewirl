import assert from "node:assert/strict";

/** Waiting in the interface checks: for what is expected, not for a guess at how long it takes. */
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

/** Waits for `test` to become true and says whether it did. A slow computer takes longer; a defect never gets there. */
export async function within(ms, test) {
  for (const end = Date.now() + ms; ; await pause(40)) {
    if (await test()) return true;
    if (Date.now() > end) return false;
  }
}

/** Reads until the answer has stayed the same for `quiet` ms, and returns it. */
export async function settled(read, quiet = 900, most = 10_000) {
  let last = await read(), since = Date.now();
  for (const end = since + most; Date.now() < end && Date.now() - since < quiet; ) {
    await pause(60);
    const now = await read();
    if (now !== last) [last, since] = [now, Date.now()];
  }
  return last;
}

/** The same as assert.deepEqual, for an answer that arrives a moment later. */
export async function soon(read, expected, ...message) {
  for (const end = Date.now() + 5000; ; await pause(40)) {
    try { return assert.deepEqual(await read(), expected, ...message); }
    catch (error) { if (Date.now() > end) throw error; }
  }
}

/** The same as `settled` for a measurement, such as a bounding box: returns it once it holds still. */
export const still = async (read, quiet = 250) => JSON.parse(await settled(async () => JSON.stringify((await read()) ?? null), quiet));
