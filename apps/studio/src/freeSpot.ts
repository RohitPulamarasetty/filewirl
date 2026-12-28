type Box = { x: number; y: number; width: number; height: number };

/** A place for a new box that no other box starts at, so it never hides on top of one just added.
 *  Moves down and to the right in steps, and stays where it was asked for when nothing is in the way
 *  or the page has no room. `whole` keeps pixels whole. */
export function freeSpot<T extends Box>(box: T, others: Box[], pageWidth: number, pageHeight: number, whole = false): T {
  const step = (length: number) => (whole ? Math.max(1, Math.round(length)) : length);
  const near = (a: number, b: number, length: number) => Math.abs(a - b) < length / 100;
  for (let n = 0; n < 64; n++) {
    const x = box.x + n * step(box.width / 5), y = box.y + n * step(box.height / 2);
    if (n && (x + box.width > pageWidth || y + box.height > pageHeight)) break;
    if (!others.some((o) => near(o.x, x, box.width) && near(o.y, y, box.height))) return { ...box, x, y };
  }
  return box;
}
