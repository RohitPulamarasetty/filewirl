import { untrack } from "svelte";

/** One notification system for the whole app. Messages are plain language; details stay behind a button. */
export type ToastKind = "success" | "info" | "warning" | "error" | "processing" | "partial";
export type ToastAction = { label: string; run: () => void };
export type Toast = {
  id: number;
  kind: ToastKind;
  title: string;
  body?: string;
  key?: string;
  /** Real progress only: set by whoever is doing the work. */
  progress?: { value: number; max: number };
  actions?: ToastAction[];
};

let next = 1;
export const toasts = $state<{ items: Toast[] }>({ items: [] });

/** At most this many are shown at once. The oldest that would close by itself makes
    room first, so a new message never hides a problem nobody has read. */
const LIMIT = 4;

type Options = { progress?: Toast["progress"]; actions?: ToastAction[] };

/**
 * Shows a notification. A repeated `key` replaces the earlier one in place (same slot, same id)
 * instead of stacking a copy, so a "Working" toast turns into "Done" without a second card.
 * Success and info close themselves; warnings, errors, partial results and work in progress stay.
 */
export function notify(kind: ToastKind, title: string, body?: string, key?: string, options: Options = {}): number {
  return untrack(() => put(kind, title, body, key, options));
}
function put(kind: ToastKind, title: string, body: string | undefined, key: string | undefined, options: Options): number {
  const at = key ? toasts.items.findIndex((t) => t.key === key) : -1;
  if (at >= 0) {
    const id = toasts.items[at].id;
    const items = [...toasts.items];
    items[at] = { id, kind, title, body, key, ...options };
    toasts.items = items;
    return id;
  }
  const id = next++;
  const items = [...toasts.items, { id, kind, title, body, key, ...options }];
  while (items.length > LIMIT) items.splice(Math.max(0, items.slice(0, -1).findIndex((t) => lifetime(t) > 0)), 1);
  toasts.items = items;
  return id;
}

export function dismiss(id: number) {
  toasts.items = toasts.items.filter((t) => t.id !== id);
}

export function dismissKey(key: string) {
  untrack(() => { toasts.items = toasts.items.filter((t) => t.key !== key); });
}

/** Milliseconds a toast stays, or 0 when it must be dismissed by the user. Long text stays longer. */
export function lifetime(t: Toast): number {
  if (t.kind !== "success" && t.kind !== "info") return 0;
  const words = `${t.title} ${t.body ?? ""}`.trim().split(/\s+/).length;
  return Math.min(6000, Math.max(4500, 2500 + words * 330));
}
