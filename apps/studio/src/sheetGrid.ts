export type ColumnFacts = { index: number; filled: number; empty: number; distinct: number; numbers: number; sum: number; least: number | null; greatest: number | null };
export type TablePreview = {
  sheets: string[]; sheet: string; first_row?: number; rows: string[][]; total_rows: number; total_columns: number;
  delimiter: string | null; notices: string[]; matches?: [number, number][]; match_count?: number; column?: ColumnFacts | null;
};
export type TableView = { first_row: number; max_rows: number; max_columns: number; find?: string; column?: number; header?: boolean };

export const CHUNK = 300;
export const MOST_COLUMNS = 100;

export const columnLetter = (n: number): string => (n >= 26 ? columnLetter(Math.floor(n / 26) - 1) : "") + String.fromCharCode(65 + (n % 26));

/** The number a cell holds as written, or null. */
export function numberIn(text: string): number | null {
  const t = text.trim();
  return t && /\d/.test(t) && Number.isFinite(Number(t)) ? Number(t) : null;
}

const plain = new Intl.NumberFormat("en-US", { maximumFractionDigits: 6 });
export const figure = (n: number) => plain.format(n);

/** Column widths in pixels, from the rows seen first: wide enough to read, never more than a third of a screen. */
export function widthsFor(rows: string[][], columns: number): number[] {
  return Array.from({ length: columns }, (_, c) => {
    const longest = rows.slice(0, 100).reduce((most, row) => Math.max(most, (row[c] ?? "").length), 0);
    return Math.round(Math.min(320, Math.max(84, longest * 7.6 + 28)));
  });
}

/** A block of cells as tab-separated text, the form spreadsheets paste. */
export function asTsv(rows: string[][]): string {
  return rows.map((row) => row.map((cell) => (/["\t\n\r]/.test(cell) ? `"${cell.replaceAll('"', '""')}"` : cell)).join("\t")).join("\n");
}
