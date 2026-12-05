/** "33–34" when tile sides differ, "512" when they are all the same. */
export function tileSpan(values: number[]): string {
  if (!values.length) return "";
  const low = Math.min(...values), high = Math.max(...values);
  return low === high ? `${low}` : `${low}–${high}`;
}
