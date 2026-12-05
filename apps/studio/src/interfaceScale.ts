/**
 * Application-wide interface scale (Command/Control +, −, 0).
 * Native builds scale the whole webview; a plain browser preview falls back to CSS zoom.
 * Independent from image-canvas zoom.
 */
import { getCurrentWebview } from "@tauri-apps/api/webview";

export const scaleSteps = [0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.4, 1.6, 1.8, 2] as const;
export const minScale = scaleSteps[0];
export const maxScale = scaleSteps[scaleSteps.length - 1];
const storageKey = "filewirl-interface-scale";

export const isMac =
  typeof navigator !== "undefined" &&
  /mac|iphone|ipad/i.test(
    (navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData?.platform ??
      navigator.platform ??
      "",
  );
export const modKey = isMac ? "⌘" : "Ctrl";

export function clampScale(value: number) {
  if (!Number.isFinite(value)) return 1;
  return Math.round(Math.min(maxScale, Math.max(minScale, value)) * 100) / 100;
}

export function savedScale() {
  try {
    const value = Number(localStorage.getItem(storageKey));
    return value ? clampScale(value) : 1;
  } catch {
    return 1;
  }
}

/** The next step above or below the current scale, snapping custom values onto the ladder. */
export function stepScale(current: number, direction: 1 | -1) {
  if (direction > 0) return scaleSteps.find((s) => s > current + 0.001) ?? maxScale;
  return [...scaleSteps].reverse().find((s) => s < current - 0.001) ?? minScale;
}

const native = () =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function applyScale(value: number) {
  const scale = clampScale(value);
  try {
    localStorage.setItem(storageKey, String(scale));
  } catch {}
  document.documentElement.dataset.interfaceScale = String(scale);
  if (native()) {
    try {
      await getCurrentWebview().setZoom(scale);
      document.documentElement.style.removeProperty("zoom");
      return scale;
    } catch {
      /* fall through to CSS zoom when the native call is unavailable */
    }
  }
  document.documentElement.style.setProperty("zoom", String(scale));
  return scale;
}

/**
 * Maps a key event onto a scale action. Accepts layouts where + needs Shift
 * (US "=" key), dedicated + keys and the numeric keypad.
 */
export function scaleShortcut(event: KeyboardEvent): 1 | -1 | 0 | null {
  const primary = isMac ? event.metaKey : event.ctrlKey;
  if (!primary || event.altKey) return null;
  const { key, code } = event;
  if (key === "+" || key === "=" || code === "NumpadAdd" || (code === "Equal" && key !== "-")) return 1;
  if (key === "-" || key === "_" || key === "−" || code === "NumpadSubtract" || code === "Minus") return -1;
  if (key === "0" || code === "Digit0" || code === "Numpad0") return 0;
  return null;
}
