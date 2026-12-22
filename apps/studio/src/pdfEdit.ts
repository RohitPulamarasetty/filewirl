// The page editor's model: what was put on the pages, and the request the
// engine reads. Rectangles are fractions of the page as displayed.
import { parseRanges } from "./pdfPages.ts";

export type Rect = { x: number; y: number; width: number; height: number };
export type Scope = "page" | "all" | "range";
export type Spread = { page: number; scope: Scope; range: string };
export type MarkKind =
  | "signature" | "initials" | "image" | "text" | "date"
  | "highlight" | "underline" | "strikeout" | "rectangle" | "ellipse" | "line" | "arrow" | "ink" | "note";
/** A point as fractions: of the page, or of a mark's own box. */
export type Point = [number, number];
export type Mark = Spread & {
  key: number;
  kind: MarkKind;
  rect: Rect;
  /** A PNG or JPEG data URL, for signatures, initials and pictures. */
  picture: string;
  removeWhite: boolean;
  /** Recolour the picture with `color`. */
  recolour: boolean;
  color: string;
  /** Typed text, or a note's and annotation's comment. */
  text: string;
  /** Points; 0 fits the box. */
  size: number;
  opacity: number;
  /** Degrees clockwise about the centre, for pictures and text. */
  angle?: number;
  align?: "left" | "center" | "right";
  bold?: boolean;
  italic?: boolean;
  /** Line thickness in points. */
  stroke?: number;
  /** Strokes of ink, or a line's two ends, as fractions of `rect`. */
  strokes?: Point[][];
  /** The lines of text a mark covers, as fractions of `rect`. */
  parts?: Rect[];
};
export type Word = { text: string; rect: Rect; line: number };
export type Area = Spread & { key: number; rect: Rect };

export const MAX_ITEMS = 500;
export const picturedKinds: MarkKind[] = ["signature", "initials", "image"];
export const annotationKinds: MarkKind[] = ["highlight", "underline", "strikeout", "rectangle", "ellipse", "line", "arrow", "ink", "note"];
/** Kinds that follow words on the page. */
export const wordKinds: MarkKind[] = ["highlight", "underline", "strikeout"];
export const strokedKinds: MarkKind[] = ["rectangle", "ellipse", "line", "arrow", "ink"];
export const defaultStroke = 1.5;

export const rgb = (hex: string): [number, number, number] =>
  [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) || 0) as [number, number, number];

/** Keeps a box on the page and at least a few pixels wide. */
export function clampRect(r: Rect): Rect {
  const width = Math.min(1, Math.max(0.01, r.width));
  const height = Math.min(1, Math.max(0.008, r.height));
  const x = Math.min(1 - width, Math.max(0, r.x));
  const y = Math.min(1 - height, Math.max(0, r.y));
  return { x, y, width, height };
}

/** The pages one placement lands on, or why the range can't be read. */
export function pagesFor(spread: Spread, count: number): number[] | string {
  if (spread.scope === "page") return [spread.page];
  if (spread.scope === "all") return Array.from({ length: count }, (_, i) => i + 1);
  const ranges = parseRanges(spread.range, count);
  if (typeof ranges === "string") return ranges;
  const set = new Set<number>();
  for (const [a, b] of ranges) for (let p = a; p <= b; p++) set.add(p);
  return [...set].sort((a, b) => a - b);
}

export const onPage = (spread: Spread, page: number, count: number) => {
  const pages = pagesFor(spread, count);
  return typeof pages === "string" ? spread.page === page : pages.includes(page);
};

/** `ranges` for the engine; empty means every page. */
export function engineRanges(all: boolean, text: string, count: number): [number, number][] | string {
  if (all) return [];
  return parseRanges(text, count) as [number, number][] | string;
}

/** The box around some rectangles, and each as a fraction of it. */
export function within(rects: Rect[]): { rect: Rect; parts: Rect[] } {
  const x = Math.min(...rects.map((r) => r.x)), y = Math.min(...rects.map((r) => r.y));
  const right = Math.max(...rects.map((r) => r.x + r.width)), bottom = Math.max(...rects.map((r) => r.y + r.height));
  const rect = clampRect({ x, y, width: right - x, height: bottom - y });
  return { rect, parts: rects.map((r) => ({ x: (r.x - rect.x) / rect.width, y: (r.y - rect.y) / rect.height, width: r.width / rect.width, height: r.height / rect.height })) };
}
/** The box around some strokes, and their points as fractions of it. */
export function strokesWithin(strokes: Point[][]): { rect: Rect; strokes: Point[][] } {
  const points = strokes.flat();
  let [left, top, right, bottom] = [1, 1, 0, 0];
  for (const [x, y] of points) [left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y)];
  // A flat line keeps its place in the middle of the smallest box.
  const wide = Math.max(0.01, right - left), tall = Math.max(0.008, bottom - top);
  const rect = clampRect({ x: left - (wide - (right - left)) / 2, y: top - (tall - (bottom - top)) / 2, width: wide, height: tall });
  return { rect, strokes: strokes.map((s) => s.map(([x, y]) => [(x - rect.x) / rect.width, (y - rect.y) / rect.height])) };
}
const unit = (v: number) => Math.min(1, Math.max(0, v));
const onto = (r: Rect, [x, y]: Point): Point => [unit(r.x + x * r.width), unit(r.y + y * r.height)];

/**
 * The words between two points, as someone dragging over text expects: from the
 * word nearest the start to the word nearest the end. One rectangle per line,
 * or nothing when either point is away from text.
 */
export function wordsBetween(words: Word[], from: Point, to: Point): Rect[] {
  const nearest = ([x, y]: Point) => {
    let best = -1, distance = 0.02;
    words.forEach(({ rect: r }, i) => {
      const away = Math.hypot(Math.max(r.x - x, 0, x - r.x - r.width), Math.max(r.y - y, 0, y - r.y - r.height));
      if (away < distance) [best, distance] = [i, away];
    });
    return best;
  };
  const [a, b] = [nearest(from), nearest(to)];
  if (a < 0 || b < 0) return [];
  const lines = new Map<number, Rect[]>();
  for (const word of words.slice(Math.min(a, b), Math.max(a, b) + 1)) lines.set(word.line, [...(lines.get(word.line) ?? []), word.rect]);
  return [...lines.values()].map((rects) => {
    const x = Math.min(...rects.map((r) => r.x)), y = Math.min(...rects.map((r) => r.y));
    return { x, y, width: Math.max(...rects.map((r) => r.x + r.width)) - x, height: Math.max(...rects.map((r) => r.y + r.height)) - y };
  });
}

const base64 = (url: string) => url.slice(url.indexOf(",") + 1);

/**
 * The `place` action. Each picture is listed once and items refer to it by its
 * position, so one signature on many pages is sent once.
 */
export function placeAction(marks: Mark[], count: number) {
  const pictures: string[] = [];
  const items: Record<string, unknown>[] = [];
  for (const mark of marks) {
    const pages = pagesFor(mark, count);
    if (typeof pages === "string") return pages;
    const rect = clampRect(mark.rect);
    const color = rgb(mark.color);
    let item: Record<string, unknown>;
    if (picturedKinds.includes(mark.kind)) {
      const data = base64(mark.picture);
      let at = pictures.indexOf(data);
      if (at < 0) at = pictures.push(data) - 1;
      item = { kind: "image", rect, source: { path: String(at) }, opacity: mark.opacity, remove_white: mark.removeWhite };
      if (mark.angle) item.angle = mark.angle;
      if (mark.recolour) item.ink = color;
    } else if (mark.kind === "text" || mark.kind === "date") {
      if (!mark.text.trim()) return "Enter the text, or delete the empty box.";
      item = { kind: "text", rect, text: mark.text.trim(), color, opacity: mark.opacity };
      if (mark.size) item.size = mark.size;
      if (mark.angle) item.angle = mark.angle;
      if (mark.align && mark.align !== "left") item.align = mark.align;
      if (mark.bold) item.bold = true;
      if (mark.italic) item.italic = true;
    } else if (mark.kind === "note") {
      if (!mark.text.trim()) return "Write the note, or delete it.";
      item = { kind: "note", x: rect.x, y: rect.y, contents: mark.text.trim(), color };
    } else if (mark.kind === "rectangle" || mark.kind === "ellipse") {
      item = { kind: mark.kind, rect, color, contents: mark.text };
    } else if (mark.kind === "line" || mark.kind === "arrow") {
      const [from, to] = mark.strokes![0].map((p) => onto(rect, p));
      item = { kind: "line", from, to, arrow: mark.kind === "arrow", color, contents: mark.text };
    } else if (mark.kind === "ink") {
      item = { kind: "ink", strokes: mark.strokes!.map((s) => s.map((p) => onto(rect, p))), color, contents: mark.text };
    } else {
      const rects = mark.parts?.map((p) => clampRect({ x: rect.x + p.x * rect.width, y: rect.y + p.y * rect.height, width: p.width * rect.width, height: p.height * rect.height })) ?? [rect];
      item = { kind: mark.kind, rects, color, contents: mark.text };
    }
    if (mark.stroke && mark.stroke !== defaultStroke) item.width = mark.stroke;
    for (const page of pages) items.push({ ...item, page });
    if (items.length > MAX_ITEMS) return `That is more than ${MAX_ITEMS} placements. Use fewer pages, or save in parts.`;
  }
  if (!items.length) return "Add something to a page first.";
  return { action: { kind: "place", items }, pictures };
}

export function redactAreas(areas: Area[], count: number) {
  const list: { page: number; rect: Rect }[] = [];
  for (const area of areas) {
    const pages = pagesFor(area, count);
    if (typeof pages === "string") return pages;
    for (const page of pages) list.push({ page, rect: clampRect(area.rect) });
    if (list.length > 5000) return "Mark fewer areas, or save in parts.";
  }
  if (!list.length) return "Mark at least one area to remove.";
  return list;
}

export type Field = {
  name: string;
  kind: "text" | "checkbox" | "radio" | "combo" | "list" | "button" | "signature";
  value: boolean | string | string[] | null;
  options: string[];
  read_only: boolean;
  required: boolean;
  multiline: boolean;
  editable: boolean;
  multi_select: boolean;
  max_length: number | null;
  widgets: { page: number; rect: Rect; option: string | null }[];
};
export const fillable = (f: Field) => !f.read_only && f.kind !== "button" && f.kind !== "signature";
export function startValue(f: Field): boolean | string | string[] {
  if (f.kind === "checkbox") return f.value === true;
  if (f.multi_select) return Array.isArray(f.value) ? [...f.value] : typeof f.value === "string" && f.value ? [f.value] : [];
  return typeof f.value === "string" ? f.value : "";
}
/** Only what differs from the file is written. */
export function changedValues(fields: Field[], values: Record<string, boolean | string | string[]>) {
  return Object.fromEntries(
    fields
      .filter((f) => fillable(f) && f.name in values && JSON.stringify(values[f.name]) !== JSON.stringify(startValue(f)))
      .map((f) => [f.name, values[f.name]]),
  );
}
