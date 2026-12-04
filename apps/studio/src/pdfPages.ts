/** Page model for the PDF workspace. Pure functions so they can be tested alone. */
export type PdfInfo = {
  pages: number;
  version: string;
  bytes: number;
  title: string | null;
  author: string | null;
  subject: string | null;
  keywords: string | null;
  creator: string | null;
  producer: string | null;
  xmp: boolean;
  outlines: boolean;
  forms: boolean;
  tagged: boolean;
  /** `[width, height, rotate]` in points, before rotation. */
  sizes: [number, number, number][];
};
export type PdfDocument = { id: string; name: string; info: PdfInfo };
export type PdfPage = {
  key: string;
  doc: string;
  /** 1-based page number in its document. */
  page: number;
  /** Rotation the page already has. */
  base: number;
  /** Rotation added here, clockwise. */
  rotate: number;
  width: number;
  height: number;
};
export type PdfRun = { document: string; first: number; last: number; rotate: number };

let serial = 0;
export function pagesOf(doc: PdfDocument): PdfPage[] {
  return doc.info.sizes.map(([width, height, base], i) => ({
    key: `${doc.id}:${i + 1}:${serial++}`,
    doc: doc.id,
    page: i + 1,
    base,
    rotate: 0,
    width,
    height,
  }));
}

/** Width and height as the page will appear after all rotation. */
export function shown(page: PdfPage): { width: number; height: number; turn: number } {
  const turn = (page.base + page.rotate) % 360;
  return turn % 180
    ? { width: page.height, height: page.width, turn }
    : { width: page.width, height: page.height, turn };
}

/** Compresses an ordered page list into the fewest runs the engine accepts. */
export function toRuns(pages: PdfPage[]): PdfRun[] {
  const runs: PdfRun[] = [];
  for (const p of pages) {
    const last = runs[runs.length - 1];
    if (last && last.document === p.doc && last.rotate === p.rotate && last.last + 1 === p.page)
      last.last = p.page;
    else runs.push({ document: p.doc, first: p.page, last: p.page, rotate: p.rotate });
  }
  return runs;
}

/**
 * Parses page ranges such as `1-3, 5, 8-` against a page count.
 * Returns the ranges in order, or a sentence explaining the problem.
 */
export function parseRanges(text: string, count: number): [number, number][] | string {
  const parts = text.split(/[,;\s]+/).filter(Boolean);
  if (!parts.length) return "Enter pages such as 1-3, 5.";
  const ranges: [number, number][] = [];
  for (const part of parts) {
    const match = /^(\d+)?(?:(-|–)(\d+)?)?$/.exec(part);
    if (!match || (!match[1] && !match[3])) return `“${part}” isn't a page or range.`;
    const first = match[1] ? Number(match[1]) : 1;
    const last = match[2] ? (match[3] ? Number(match[3]) : count) : first;
    if (first < 1 || last > count || first > last)
      return `“${part}” is outside pages 1–${count}.`;
    ranges.push([first, last]);
  }
  return ranges;
}

/** Page numbers covered by ranges, without repeats, in reading order. */
export function pagesIn(ranges: [number, number][]): number[] {
  const set = new Set<number>();
  for (const [a, b] of ranges) for (let n = a; n <= b; n++) set.add(n);
  return [...set].sort((a, b) => a - b);
}

/** Describes the files a split produces. */
export function splitParts(
  mode: "every" | "chunks" | "ranges",
  count: number,
  size: number,
  ranges: [number, number][],
): [number, number][] {
  if (mode === "every") return Array.from({ length: count }, (_, i) => [i + 1, i + 1]);
  if (mode === "chunks") {
    const parts: [number, number][] = [];
    for (let first = 1; first <= count; first += size)
      parts.push([first, Math.min(count, first + size - 1)]);
    return parts;
  }
  return ranges;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  return `${value.toFixed(value < 10 ? 1 : 0)} ${units[unit]}`;
}

/** Paper name for common sizes, within a point of tolerance. */
export function paperName(width: number, height: number): string {
  const [a, b] = [Math.min(width, height), Math.max(width, height)];
  const sizes: [string, number, number][] = [
    ["A3", 842, 1191],
    ["A4", 595, 842],
    ["A5", 420, 595],
    ["Letter", 612, 792],
    ["Legal", 612, 1008],
  ];
  const found = sizes.find(([, w, h]) => Math.abs(a - w) <= 1.5 && Math.abs(b - h) <= 1.5);
  return found ? found[0] : `${Math.round((a * 25.4) / 72)} × ${Math.round((b * 25.4) / 72)} mm`;
}
