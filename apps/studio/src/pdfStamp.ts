/** Where crates/core/src/pdf_stamp.rs draws page numbers and watermarks, for the
 * preview. Keep the two in step. Distances are points on the page as shown
 * (after its rotation), measured here from the top left. */

/** The engine's defaults; Studio does not change them. */
export const STAMP_MARGIN = 28;
export const NUMBER_COLOUR = "rgb(0 0 0)";
export const WATERMARK_COLOUR = "rgb(128 128 128)";
/** The engine's limits. */
export const MAX_FORMAT = 80;
export const MAX_START = 1_000_000;
export const MAX_WATERMARK = 200;
/** The engine's first choices of installed font, in its order. */
export const STAMP_FONT =
  'Helvetica, "Helvetica Neue", Arial, "Liberation Sans", "DejaVu Sans", "Noto Sans", sans-serif';

export type Mark = {
  text: string;
  x: number;
  /** The baseline. */
  y: number;
  width: number;
  size: number;
  /** Clockwise degrees about (x, y). */
  angle: number;
};

let context: CanvasRenderingContext2D | null = null;
/** Width of `text` in points at `size`. */
export function textWidth(text: string, size: number) {
  context ??= document.createElement("canvas").getContext("2d")!;
  context.font = `100px ${STAMP_FONT}`;
  return (context.measureText(text).width * size) / 100;
}

/** `place` in the engine. */
export function placeMark(text: string, position: string, w: number, h: number, width: number, size: number): Mark {
  const x = position.endsWith("left")
    ? STAMP_MARGIN
    : position.endsWith("right")
      ? w - STAMP_MARGIN - width
      : (w - width) / 2;
  // PDF baselines count up from the bottom of the page.
  const up = position.startsWith("top")
    ? h - STAMP_MARGIN - size * 0.75
    : position.startsWith("bottom")
      ? STAMP_MARGIN
      : (h - size * 0.7) / 2;
  return { text, x, y: h - up, width, size, angle: 0 };
}

export function watermarkMark(text: string, position: string, diagonal: boolean, w: number, h: number, width: number, size: number): Mark {
  if (!(diagonal && position === "center")) return placeMark(text, position, w, h, width, size);
  const angle = Math.atan2(h, w);
  const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
  const x = w / 2 - ((cos * width) / 2 - sin * size * 0.35);
  const up = h / 2 - ((sin * width) / 2 + cos * size * 0.35);
  return { text, x, y: h - up, width, size, angle: (-angle * 180) / Math.PI };
}

/** The text on 1-based `page`, or null when that page gets no number. */
export function pageNumberText(format: string, start: number, skipFirst: boolean, page: number, pages: number) {
  if (skipFirst && page === 1) return null;
  const skipped = skipFirst ? 1 : 0;
  const value = start + page - 1 - skipped;
  const total = start + Math.max(0, pages - skipped - 1);
  return format.replaceAll("{n}", String(value)).replaceAll("{total}", String(total));
}
