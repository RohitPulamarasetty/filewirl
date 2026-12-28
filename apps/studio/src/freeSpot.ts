type Box = { x: number; y: number; width: number; height: number };

/** A place for a new box that no other box starts at, so it never hides on top of one just added.
 *  Moves down in steps, and to the right as far as the page reaches; then up from where it was asked for.
 *  Stays there when nothing is in the way or the page is full. `whole` keeps pixels whole. */
export function freeSpot<T extends Box>(box: T, others: Box[], pageWidth: number, pageHeight: number, whole = false): T {
  const step = (length: number) => (whole ? Math.max(1, Math.round(length)) : length);
  const near = (a: number, b: number, length: number) => Math.abs(a - b) < length / 100;
  for (const way of [1, -1])
    for (let n = 0; n < 64; n++) {
      const x = Math.max(box.x, Math.min(box.x + n * step(box.width / 5), pageWidth - box.width)), y = box.y + way * n * step(box.height / 2);
      if (n && (y < 0 || y + box.height > pageHeight)) break;
      if (!others.some((o) => near(o.x, x, box.width) && near(o.y, y, box.height))) return { ...box, x, y };
    }
  return box;
}
