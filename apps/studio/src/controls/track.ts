/** The coloured part of a slider's track: from its start, or from zero when it
 *  goes both ways, to the handle. Drawn by the shared style in design.css. */
export function track(value: number, min: number, max: number) {
  const part = (n: number) => (max > min && Number.isFinite(n) ? Math.min(1, Math.max(0, (n - min) / (max - min))) : 0);
  const to = part(value);
  // -1 is past the rounded end, so the colour starts at the very edge.
  if (!(min < 0 && max > 0)) return `--from:-1;--to:${to}`;
  const zero = part(0);
  return `--from:${Math.min(zero, to)};--to:${Math.max(zero, to)}`;
}
