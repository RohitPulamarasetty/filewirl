/** Where crates/core/src/pdf_stamp.rs draws page numbers and watermarks, for the
 * preview. Keep the two in step. Distances are points on the page as shown
 * (after its rotation), measured here from the top left. */

/** The engine's defaults; Studio does not change them. */
export const STAMP_MARGIN = 28;
/** The engine's limits. */
export const MAX_FORMAT = 80;
export const MAX_START = 999_999_999;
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

export type Watermark = {
  text: string;
  position: string;
  size: number;
  /** Corner to corner; the engine turns only centred or repeated text. */
  diagonal: boolean;
  /** Degrees anticlockwise; replaces `diagonal`. */
  angle: number | null;
  tile: boolean;
  gap: number;
};
const MAX_TILES = 3000;

/** `watermark_places` in the engine: one mark, or one per repeat. */
export function watermarkMarks(o: Watermark, w: number, h: number, width: number): Mark[] {
  const { text, size } = o;
  const centred = o.tile || o.position === "center";
  const angle = o.angle !== null ? (o.angle * Math.PI) / 180 : o.diagonal && centred ? Math.atan2(h, w) : 0;
  if (angle === 0 && !o.tile) return [placeMark(text, o.position, w, h, width, size)];
  const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
  // `up` counts from the bottom of the page, as in the engine.
  const at = (x: number, up: number): Mark => ({
    text,
    x: x - ((cos * width) / 2 - sin * size * 0.35),
    y: h - (up - ((sin * width) / 2 + cos * size * 0.35)),
    width,
    size,
    angle: (-angle * 180) / Math.PI,
  });
  const cap = size * 0.7;
  const boxW = Math.abs(cos) * width + Math.abs(sin) * cap;
  const boxH = Math.abs(sin) * width + Math.abs(cos) * cap;
  if (!o.tile) {
    const x = placeMark(text, o.position, w, h, boxW, 0).x + boxW / 2;
    const up = o.position.startsWith("top")
      ? h - STAMP_MARGIN - boxH / 2
      : o.position.startsWith("bottom")
        ? STAMP_MARGIN + boxH / 2
        : h / 2;
    return [at(x, up)];
  }
  const reach = Math.hypot(w, h) / 2;
  let [across, rise] = [width + o.gap, cap + o.gap];
  const count = ((2 * reach) / across + 2) * ((2 * reach) / rise + 2);
  if (count > MAX_TILES) {
    const grow = Math.sqrt(count / MAX_TILES);
    across *= grow;
    rise *= grow;
  }
  const [columns, rows] = [Math.ceil(reach / across) + 1, Math.ceil(reach / rise)];
  const marks: Mark[] = [];
  for (let row = -rows; row <= rows; row++) {
    const shift = row % 2 === 0 ? 0 : across / 2;
    for (let column = -columns; column <= columns; column++) {
      const [dx, dy] = [column * across + shift, row * rise];
      const x = w / 2 + cos * dx - sin * dy;
      const up = h / 2 + sin * dx + cos * dy;
      if (x > -boxW / 2 && x < w + boxW / 2 && up > -boxH / 2 && up < h + boxH / 2) marks.push(at(x, up));
    }
  }
  return marks;
}

/** The text on 1-based `page`, or null when that page gets no number. */
export function pageNumberText(format: string, start: number, skipFirst: boolean, page: number, pages: number, digits = 0) {
  if (skipFirst && page === 1) return null;
  const skipped = skipFirst ? 1 : 0;
  const value = start + page - 1 - skipped;
  const total = start + Math.max(0, pages - skipped - 1);
  return format.replaceAll("{n}", String(value).padStart(digits, "0")).replaceAll("{total}", String(total));
}
