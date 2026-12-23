/** Reads the comparison report the engine saves: a unified list of changed lines. */
export type Change = { t: string; changed: boolean }[];
export type Row =
  | { kind: "gap"; lines: number }
  | { kind: "same" | "del" | "add"; old: number; new: number; text: Change };
export type Pair = { gap: number } | { left?: Row; right?: Row };

/** Marks what differs between two versions of a line, by what they share at each end. */
export function within(a: string, b: string): [Change, Change] {
  let head = 0;
  while (head < a.length && head < b.length && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  // Lines with little in common read better coloured whole.
  if (head + tail < Math.min(a.length, b.length) * 0.3) return [[{ t: a, changed: false }], [{ t: b, changed: false }]];
  const cut = (s: string): Change =>
    [{ t: s.slice(0, head), changed: false }, { t: s.slice(head, s.length - tail), changed: true }, { t: s.slice(s.length - tail), changed: false }].filter((p) => p.t);
  return [cut(a), cut(b)];
}

export function readChanges(report: string): Row[] {
  const lines = report.split("\n");
  const first = lines.findIndex((l) => /^@@ -\d+,\d+ \+\d+,\d+ @@$/.test(l));
  if (first < 0) return [];
  const rows: Row[] = [];
  let before = 1, after = 1;
  for (const line of lines.slice(first)) {
    const at = /^@@ -(\d+),(\d+) \+(\d+),(\d+) @@$/.exec(line);
    if (at) {
      // An empty side counts from the line before it.
      const from = Number(at[1]) + (at[2] === "0" ? 1 : 0);
      if (from > before) rows.push({ kind: "gap", lines: from - before });
      before = from;
      after = Number(at[3]) + (at[4] === "0" ? 1 : 0);
      continue;
    }
    const kind = ({ " ": "same", "-": "del", "+": "add" } as const)[line[0]];
    if (!kind) continue;
    rows.push({ kind, old: before, new: after, text: [{ t: line.slice(1).replace(/\r$/, ""), changed: false }] });
    if (kind !== "add") before++;
    if (kind !== "del") after++;
  }
  // A line taken out and one put in its place are shown as one change.
  for (let i = 0; i < rows.length; ) {
    if (rows[i].kind !== "del") { i++; continue; }
    let dels = i;
    while (rows[dels]?.kind === "del") dels++;
    let adds = dels;
    while (rows[adds]?.kind === "add") adds++;
    for (let k = 0; k < Math.min(dels - i, adds - dels); k++) {
      const a = rows[i + k] as Exclude<Row, { kind: "gap" }>, b = rows[dels + k] as Exclude<Row, { kind: "gap" }>;
      [a.text, b.text] = within(a.text[0].t, b.text[0].t);
    }
    i = adds;
  }
  return rows;
}

/** The same rows as two columns. */
export function sideBySide(rows: Row[]): Pair[] {
  const out: Pair[] = [];
  for (let i = 0; i < rows.length; ) {
    const row = rows[i];
    if (row.kind === "gap") { out.push({ gap: row.lines }); i++; continue; }
    if (row.kind === "same") { out.push({ left: row, right: row }); i++; continue; }
    const gone: Row[] = [], come: Row[] = [];
    while (rows[i]?.kind === "del") gone.push(rows[i++]);
    while (rows[i]?.kind === "add") come.push(rows[i++]);
    for (let k = 0; k < Math.max(gone.length, come.length); k++) out.push({ left: gone[k], right: come[k] });
  }
  return out;
}
