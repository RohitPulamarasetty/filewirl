/** Why `value` cannot be used, or "" when it can. */
export function numberProblem(value: unknown, min: number, max: number, step: number, unit = ""): string {
  const range = `Use ${min.toLocaleString("en-US")} to ${max.toLocaleString("en-US")}${unit ? ` ${unit}` : ""}.`;
  if (typeof value !== "number" || !Number.isFinite(value) || value < min || value > max) return range;
  // A whole-number step means the engine takes whole numbers only.
  if (Number.isInteger(step) && Number.isInteger(min) && !Number.isInteger(value)) return "Use a whole number.";
  return "";
}

/** One press of − or +: moves by `step`, stays in range and free of float noise. */
export function stepValue(value: unknown, by: number, min: number, max: number, step: number): number {
  const from = typeof value === "number" && Number.isFinite(value) ? value : min;
  const decimals = (String(step).split(".")[1] ?? "").length;
  return Number(Math.min(max, Math.max(min, from + by * step)).toFixed(decimals));
}

/** "#abc", "ABCDEF" or " #abcdef " as "#aabbcc"; null when it is not a colour. */
export function parseHexColour(text: string): string | null {
  const digits = text.trim().replace(/^#/, "").toLowerCase();
  if (/^[0-9a-f]{3}$/.test(digits)) return `#${[...digits].map((d) => d + d).join("")}`;
  return /^[0-9a-f]{6}$/.test(digits) ? `#${digits}` : null;
}
