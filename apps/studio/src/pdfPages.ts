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
  /** Opened with a password. */
  protected: boolean;
  /** Some pages have links or notes. */
  links: boolean;
  /** `[width, height, rotate]` in points, before rotation. */
  sizes: [number, number, number][];
  /** Explicit PDF navigation labels, where defined in the source. */
  labels?: (string | null)[];
  /** Title and first page of each top-level bookmark. */
  chapters?: [string, number][];
};
export type PdfDocument = { id: string; name: string; info: PdfInfo };
export type PdfPage = {
  key: string;
  doc: string;
  /** 1-based page number in its document. */
  page: number;
  label?: string;
  /** Rotation the page already has. */
  base: number;
  /** Rotation added here, clockwise. */
  rotate: number;
  width: number;
  height: number;
  /** An empty page added here; it has no document. */
  blank?: true;
};
export type PdfBlank = { at: number; width: number; height: number };
export type PdfRun = { document: string; first: number; last: number; rotate: number };

let serial = 0;
export function pagesOf(doc: PdfDocument): PdfPage[] {
  return doc.info.sizes.map(([width, height, base], i) => ({
    key: `${doc.id}:${i + 1}:${serial++}`,
    doc: doc.id,
    page: i + 1,
    label: doc.info.labels?.[i] ?? undefined,
    base,
    rotate: 0,
    width,
    height,
  }));
}

export function copyPage(page: PdfPage): PdfPage {
  return { ...page, key: `${page.doc}:${page.page}:${serial++}` };
}

/** An empty page the size `like` is shown at. */
export function blankPage(like: PdfPage | undefined): PdfPage {
  const size = like ? shown(like) : { width: 595, height: 842 };
  return { key: `blank:${serial++}`, doc: "", page: 0, base: 0, rotate: 0, width: size.width, height: size.height, blank: true };
}
/** Where the empty pages go, for the engine. */
export function toBlanks(pages: PdfPage[]): PdfBlank[] {
  return pages.flatMap((page, at) => {
    if (!page.blank) return [];
    const { width, height } = shown(page);
    return [{ at, width, height }];
  });
}

/** Document selection can change independently of edits to its pages. */
export function syncBoard(board: PdfPage[], previous: PdfDocument[], documents: PdfDocument[]): PdfPage[] {
  const before = new Set(previous.map((doc) => doc.id));
  const retained = new Set(documents.map((doc) => doc.id));
  return [
    ...board.filter((page) => (page.blank ? documents.length : retained.has(page.doc))),
    ...documents.filter((doc) => !before.has(doc.id)).flatMap(pagesOf),
  ];
}

/** A compact set of current positions; source identities are deliberately irrelevant. */
export function positionsOf(pages: PdfPage[], selected: ReadonlySet<string>): string {
  const ranges: [number, number][] = [];
  pages.forEach((page, index) => {
    if (!selected.has(page.key)) return;
    const position = index + 1;
    const last = ranges.at(-1);
    if (last && last[1] + 1 === position) last[1] = position;
    else ranges.push([position, position]);
  });
  return ranges.map(([first, last]) => first === last ? String(first) : `${first}–${last}`).join(", ");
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
    if (p.blank) continue;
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

export type SplitMode = "every" | "chunks" | "ranges" | "bookmarks" | "size";
/** Describes the files a split produces. Splitting by size only knows them once it runs. */
export function splitParts(
  mode: SplitMode,
  count: number,
  size: number,
  ranges: [number, number][],
  chapters: [string, number][] = [],
): [number, number][] {
  if (mode === "size") return [];
  if (mode === "every") return Array.from({ length: count }, (_, i) => [i + 1, i + 1]);
  if (mode === "bookmarks") {
    const starts = chapters.map((c) => c[1]);
    if (!starts.length) return [];
    if (starts[0] > 1) starts.unshift(1);
    return starts.map((first, i) => [first, (starts[i + 1] ?? count + 1) - 1]);
  }
  if (mode === "chunks") {
    const parts: [number, number][] = [];
    for (let first = 1; first <= count; first += size)
      parts.push([first, Math.min(count, first + size - 1)]);
    return parts;
  }
  return ranges;
}

/** A file size in decimal units (1 MB is 1,000,000 bytes), as Finder and the rest of Filewirl count. */
export function formatBytes(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let value = bytes / 1000;
  let unit = 0;
  while (value >= 999.5 && unit < units.length - 1) {
    value /= 1000;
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

/**
 * Moves the pages with `keys` together so they start at `index` of the list
 * without them; their relative order is kept.
 */
export function moveKeys(pages: PdfPage[], keys: string[], index: number): PdfPage[] {
  const set = new Set(keys);
  const moving = pages.filter((p) => set.has(p.key));
  const rest = pages.filter((p) => !set.has(p.key));
  const at = Math.max(0, Math.min(index, rest.length));
  return [...rest.slice(0, at), ...moving, ...rest.slice(at)];
}

/** Keys from `anchor` to `key` inclusive, in list order, for shift-selection. */
export function rangeKeys(pages: PdfPage[], anchor: string, key: string): string[] {
  const a = pages.findIndex((p) => p.key === anchor);
  const b = pages.findIndex((p) => p.key === key);
  if (a < 0 || b < 0) return [key];
  const [from, to] = a < b ? [a, b] : [b, a];
  return pages.slice(from, to + 1).map((p) => p.key);
}

/** Lossy picture settings offered by Compress PDF; `null` keeps pictures as they are. */
export const compressionLevels = [
  { id: "balanced", label: "Recommended", note: "Smaller file, pictures still look good", images: { quality: 70, max_edge: 2000 } },
  { id: "small", label: "Smallest", note: "For email and the web; pictures look softer", images: { quality: 50, max_edge: 1400 } },
  { id: "high", label: "High quality", note: "For printing; a smaller saving", images: { quality: 85, max_edge: 3000 } },
  { id: "lossless", label: "Lossless", note: "Pictures stay exactly as they are", images: null },
] as const;
export type CompressionLevel = (typeof compressionLevels)[number]["id"];
