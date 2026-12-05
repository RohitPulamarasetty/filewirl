/** Pure helpers for the Combine images workspace, kept testable on their own. */
export type Layout = "row" | "column" | "grid";

/** `#rrggbb` as three channels; anything else is white. */
export function parseHex(value: string): [number, number, number] {
  const match = /^#([0-9a-f]{6})$/i.exec(value.trim());
  if (!match) return [255, 255, 255];
  const n = parseInt(match[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** The engine's automatic label colour: dark on light backgrounds, light otherwise. */
export function labelInk([r, g, b]: [number, number, number], clear: boolean): string {
  const luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return !clear && luma > 140 ? "#202228" : "#eceef2";
}

/** Alignment names follow the axis they affect. */
export function arrangeLabel(layout: Layout): [string, string][] {
  if (layout === "row") return [["start", "Top"], ["center", "Middle"], ["end", "Bottom"]];
  if (layout === "column") return [["start", "Left"], ["center", "Centre"], ["end", "Right"]];
  return [["start", "Top left"], ["center", "Centre"], ["end", "Bottom right"]];
}

/** Moves `ids` (in their current order) to just before position `at` of `order`. */
export function moveIds(order: string[], ids: string[], at: number): string[] {
  const before = order.slice(0, Math.max(0, at)).filter((id) => !ids.includes(id)).length;
  const rest = order.filter((id) => !ids.includes(id));
  const moving = order.filter((id) => ids.includes(id));
  return [...rest.slice(0, before), ...moving, ...rest.slice(before)];
}

type Frame = { width: number; height: number; sheetWidth: number; sheetHeight: number };
/** A sheet smaller than the viewport is centred; a larger one has a 24px margin. */
function origin(zoom: number, view: number, sheet: number) {
  return Math.max(24, (view - sheet * zoom) / 2);
}
/** Scroll offsets that keep the sheet point under `anchor` fixed while zooming. */
export function zoomAround(
  from: number,
  to: number,
  anchor: { x: number; y: number },
  scroll: { left: number; top: number },
  frame: Frame,
): { left: number; top: number } {
  const px = (scroll.left + anchor.x - origin(from, frame.width, frame.sheetWidth)) / from;
  const py = (scroll.top + anchor.y - origin(from, frame.height, frame.sheetHeight)) / from;
  return {
    left: Math.max(0, px * to + origin(to, frame.width, frame.sheetWidth) - anchor.x),
    top: Math.max(0, py * to + origin(to, frame.height, frame.sheetHeight) - anchor.y),
  };
}
