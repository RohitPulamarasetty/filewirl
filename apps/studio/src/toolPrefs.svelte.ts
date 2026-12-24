/**
 * Favourite and recently used tools, kept on this computer only. Search, Home,
 * the command palette and the catalogue share one copy so a star or a recent
 * use shows everywhere at once.
 */
import registry from "./toolRegistry.json";

const FAVOURITES = "filewirl-favourite-tools";
const RECENT = "filewirl-recent-tools";
const known = (v: unknown): v is string[] =>
  Array.isArray(v) && v.every((x) => typeof x === "string" && registry.some((t) => t.id === x));
function read(key: string): string[] {
  try {
    const value = JSON.parse(localStorage.getItem(key) ?? "[]");
    return known(value) ? value : [];
  } catch {
    return [];
  }
}
function write(key: string, value: string[]) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* Remembering tools is optional. */
  }
}

export const toolPrefs = $state({ favourites: read(FAVOURITES), recent: read(RECENT) });

export function toggleFavourite(id: string) {
  toolPrefs.favourites = toolPrefs.favourites.includes(id)
    ? toolPrefs.favourites.filter((x) => x !== id)
    : [...toolPrefs.favourites, id];
  write(FAVOURITES, toolPrefs.favourites);
}
export function noteUse(id: string) {
  if (!registry.some((t) => t.id === id)) return;
  toolPrefs.recent = [id, ...toolPrefs.recent.filter((x) => x !== id)].slice(0, 20);
  write(RECENT, toolPrefs.recent);
}
/** Other windows (or tests) may change storage; keep this copy current. */
if (typeof window !== "undefined")
  addEventListener("storage", (event) => {
    if (event.key === FAVOURITES) toolPrefs.favourites = read(FAVOURITES);
    if (event.key === RECENT) toolPrefs.recent = read(RECENT);
  });

/** Popular tools across every family Filewirl handles today. Stable on purpose. */
export const POPULAR = ["convert", "compress", "pdf-merge", "images-pdf", "resize", "pdf-compress", "document-convert", "video-convert", "ocr", "pdf-sign", "audio-convert", "pdf-split"];

/** Forget favourites and recently used tools on this computer. */
export function resetToolPrefs() {
  toolPrefs.favourites = [];
  toolPrefs.recent = [];
  write(FAVOURITES, []);
  write(RECENT, []);
}
