/**
 * Favourite, recent and most used tools, kept on this computer only. Search, Home,
 * the command palette and the catalogue share one copy so a star or a recent
 * use shows everywhere at once.
 */
import registry from "./toolRegistry.json";

const FAVOURITES = "filewirl-favourite-tools";
const RECENT = "filewirl-recent-tools";
const USES = "filewirl-tool-uses";
const DAY = 86_400_000;
/** How often a tool is opened. `score` halves every 30 days, so the list follows what someone does now. */
type Use = { count: number; score: number; at: number };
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

function readUses(): Record<string, Use> {
  try {
    const value = JSON.parse(localStorage.getItem(USES) ?? "{}");
    const good = Object.entries(value ?? {}).filter(([id, u]) => {
      const use = u as Use;
      return registry.some((t) => t.id === id) && [use?.count, use?.score, use?.at].every((n) => Number.isFinite(n) && n >= 0);
    });
    return Object.fromEntries(good) as Record<string, Use>;
  } catch {
    return {};
  }
}
const faded = (use: Use, now: number) => use.score * 0.5 ** (Math.max(0, now - use.at) / DAY / 30);

export const toolPrefs = $state({ favourites: read(FAVOURITES), recent: read(RECENT), uses: readUses() });

/** Tools by how much they are used lately. Tools remembered before counting began follow, newest first. */
export function mostUsed(now = Date.now()): string[] {
  const counted = Object.keys(toolPrefs.uses).sort((a, b) => faded(toolPrefs.uses[b], now) - faded(toolPrefs.uses[a], now));
  return [...counted, ...toolPrefs.recent.filter((id) => !toolPrefs.uses[id])];
}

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
  const now = Date.now(), before = toolPrefs.uses[id];
  toolPrefs.uses = { ...toolPrefs.uses, [id]: { count: (before?.count ?? 0) + 1, score: (before ? faded(before, now) : 0) + 1, at: now } };
  try {
    localStorage.setItem(USES, JSON.stringify(toolPrefs.uses));
  } catch {
    /* Remembering tools is optional. */
  }
}
/** Other windows (or tests) may change storage; keep this copy current. */
if (typeof window !== "undefined")
  addEventListener("storage", (event) => {
    if (event.key === FAVOURITES) toolPrefs.favourites = read(FAVOURITES);
    if (event.key === RECENT) toolPrefs.recent = read(RECENT);
    if (event.key === USES) toolPrefs.uses = readUses();
  });

/** Popular tools across every family Filewirl handles today. Stable on purpose. */
export const POPULAR = ["convert", "pdf-sign", "compress", "pdf-merge", "document-convert", "video-convert", "images-pdf", "pdf-compress", "resize", "ocr", "audio-convert", "pdf-split"];

/** Useful tools people may not know about; Home shows a few, changing weekly. */
export const IDEAS = ["pdf-sheets", "duplicates", "redact", "video-frames", "sheet-edit", "file-compare", "qr-create", "pdf-fill", "ebook-convert", "audio-split", "combine", "batch-rename", "pdf-redact", "video-mute", "office-media", "metadata", "subtitle-convert", "pdf-repair", "data-format", "archive-convert", "enhance"];

/** Forget favourites, recent and most used tools on this computer. */
export function resetToolPrefs() {
  toolPrefs.favourites = [];
  toolPrefs.recent = [];
  toolPrefs.uses = {};
  write(FAVOURITES, []);
  write(RECENT, []);
  try {
    localStorage.removeItem(USES);
  } catch {
    /* Nothing was remembered. */
  }
}
