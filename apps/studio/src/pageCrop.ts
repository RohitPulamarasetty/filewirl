/** Page margins for Crop PDF: millimetres as the page is shown. */
export type PreviewPage = { page: number; width: number; height: number; picture: string; points: [number, number] };
export type Margins = { top: number; right: number; bottom: number; left: number };
export const MM = 72 / 25.4;

/** Millimetres as fractions of this page. */
export function toEdges(mm: Margins, [w, h]: [number, number]): Margins {
  const part = (v: number, side: number) => Math.min(1, Math.max(0, ((Number(v) || 0) * MM) / side));
  return { top: part(mm.top, h), right: part(mm.right, w), bottom: part(mm.bottom, h), left: part(mm.left, w) };
}
/** Fractions of this page as whole millimetres. */
export function toMargins(edges: Margins, [w, h]: [number, number]): Margins {
  const mm = (v: number, side: number) => Math.round((v * side) / MM);
  return { top: mm(edges.top, h), right: mm(edges.right, w), bottom: mm(edges.bottom, h), left: mm(edges.left, w) };
}

/** Where a page's ink starts from each edge, 0 to 1; null for an empty page. */
export function inkEdges(pixels: Uint8ClampedArray, width: number, height: number): Margins | null {
  let [top, right, bottom, left] = [height, -1, -1, width];
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      // Nearly white counts as paper: page pictures are JPEG.
      if (pixels[i] > 238 && pixels[i + 1] > 238 && pixels[i + 2] > 238) continue;
      if (y < top) top = y;
      if (y > bottom) bottom = y;
      if (x < left) left = x;
      if (x > right) right = x;
    }
  if (right < 0) return null;
  return { top: top / height, right: 1 - (right + 1) / width, bottom: 1 - (bottom + 1) / height, left: left / width };
}

/** The least white around every page given and those behind `least`; null while all are empty. */
export async function leastWhite(pages: PreviewPage[], least: Margins | null = null): Promise<Margins | null> {
  for (const page of pages) {
    const image = new Image();
    image.src = page.picture;
    await image.decode();
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [image.naturalWidth, image.naturalHeight];
    const paint = canvas.getContext("2d", { willReadFrequently: true });
    if (!paint || !canvas.width) continue;
    paint.drawImage(image, 0, 0);
    const ink = inkEdges(paint.getImageData(0, 0, canvas.width, canvas.height).data, canvas.width, canvas.height);
    if (!ink) continue;
    const [w, h] = page.points;
    const mm = { top: (ink.top * h) / MM, right: (ink.right * w) / MM, bottom: (ink.bottom * h) / MM, left: (ink.left * w) / MM };
    least = least ? { top: Math.min(least.top, mm.top), right: Math.min(least.right, mm.right), bottom: Math.min(least.bottom, mm.bottom), left: Math.min(least.left, mm.left) } : mm;
  }
  return least;
}
/** Margins that cut only white, keeping `spare` millimetres of it. */
export function whiteMargins(least: Margins, spare = 3): Margins {
  const trim = (v: number) => Math.max(0, Math.floor(v - spare));
  return { top: trim(least.top), right: trim(least.right), bottom: trim(least.bottom), left: trim(least.left) };
}
