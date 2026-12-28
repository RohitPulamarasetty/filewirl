/** Where the pages of a long document go. Everything is worked out from the page
 *  sizes, so a page's place is known before it is drawn. */
export type Size = { width: number; height: number };
export type Fit = "width" | "page" | number;
export const zoomRange = [0.1, 5] as const;
/** CSS pixels in a point at 100%. */
export const pixels = 96 / 72;
/** Browsers stop laying out boxes taller than about 33 million pixels. */
export const tallest = 16_000_000;

export const clampZoom = (z: number) => Math.min(zoomRange[1], Math.max(zoomRange[0], z));
/** The next step up or down from any zoom. */
export function stepZoom(zoom: number, by: 1 | -1) {
  const steps = [0.1, 0.25, 0.33, 0.5, 0.67, 0.8, 1, 1.25, 1.5, 2, 2.5, 3, 4, 5];
  return by > 0 ? (steps.find((s) => s > zoom * 1.1) ?? 5) : ([...steps].reverse().find((s) => s < zoom * 0.9) ?? 0.1);
}
/** Page widths and tops at a zoom; `tops` has one more entry, the full height. */
export function placePages(sizes: Size[], fit: Fit, room: Size, gap: number, across = 1) {
  const free = Math.max(40, room.width / across), high = Math.max(40, room.height - gap);
  const widest = sizes.reduce((w, s) => Math.max(w, s.width), 1);
  const tops = new Float64Array(sizes.length + 1), scales = new Float32Array(sizes.length);
  let top = 0, widestShown = 0;
  for (let i = 0; i < sizes.length; i++) {
    const { width, height } = sizes[i];
    // Fitting the width uses one scale, so pages keep their sizes to each other.
    const scale = fit === "width" ? free / widest : fit === "page" ? Math.min(free / width, high / height) : fit * pixels;
    scales[i] = scale;
    tops[i] = top;
    top += height * scale + gap;
    widestShown = Math.max(widestShown, width * scale);
  }
  tops[sizes.length] = top;
  return { tops, scales, height: top, width: widestShown * across };
}
/** The last page starting at or above `y`. */
export function pageAt(tops: Float64Array, y: number) {
  let low = 0, high = tops.length - 2;
  while (low < high) {
    const middle = (low + high + 1) >> 1;
    if (tops[middle] <= y) low = middle;
    else high = middle - 1;
  }
  return Math.max(0, low);
}
