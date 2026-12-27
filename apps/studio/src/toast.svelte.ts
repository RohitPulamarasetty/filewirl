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
  /** Kept until dismissed, for a message whose details are shown nowhere else. */
  stay?: boolean;
};

/** Set by the app: goes back to the tool whose work is running. */
export const showWork: { run?: () => void } = {};

let next = 1;
export const toasts = $state<{ items: Toast[] }>({ items: [] });

/** At most this many are shown at once, unless more than that wait for an answer. Only a
    message that would close by itself makes room, so none hides a problem nobody has read. */
const LIMIT = 4;

/** Work whose notice was closed by hand. Its next progress message must not bring it back; its result still shows. */
const closed = new Set<string>();

type Options = { progress?: Toast["progress"]; actions?: ToastAction[]; stay?: boolean };

/**
 * Shows a notification. A repeated `key` replaces the earlier one in place (same slot, same id)
 * instead of stacking a copy, so a "Working" toast turns into "Done" without a second card.
 * Success and info close after a few seconds and a plain warning after a longer read; errors,
 * partial results, work in progress and anything with a choice to make stay.
 */
export function notify(kind: ToastKind, title: string, body?: string, key?: string, options: Options = {}): number {
  return untrack(() => put(kind, title, body, key, options));
}
function put(kind: ToastKind, title: string, body: string | undefined, key: string | undefined, options: Options): number {
  if (key && closed.has(key)) {
    if (kind === "processing") return -1;
    closed.delete(key);
  }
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
  while (items.length > LIMIT) {
    const at = items.slice(0, -1).findIndex((t) => lifetime(t) > 0);
    if (at < 0) break;
    items.splice(at, 1);
  }
  toasts.items = items;
  return id;
}

export function dismiss(id: number) {
  const gone = toasts.items.find((t) => t.id === id);
  if (gone?.key && gone.kind === "processing") closed.add(gone.key);
  toasts.items = toasts.items.filter((t) => t.id !== id);
}

/** Said by the work itself, when it ends or its tool is in view again: a later notice is a new one. */
export function dismissKey(key: string) {
  closed.delete(key);
  untrack(() => { toasts.items = toasts.items.filter((t) => t.key !== key); });
}

/** Milliseconds a toast stays, or 0 when it must be dismissed by the user. Long text stays longer. */
export function lifetime(t: Toast): number {
  // Finished work offers a way back to it, and is no problem to miss: History keeps it.
  if (!t.stay && t.kind === "success" && t.actions?.length) return 12000;
  if (t.stay || t.actions?.length || !["success", "info", "warning"].includes(t.kind)) return 0;
  const words = `${t.title} ${t.body ?? ""}`.trim().split(/\s+/).length;
  if (t.kind === "warning") return Math.min(14000, Math.max(9000, 4000 + words * 330));
  return Math.min(6000, Math.max(5000, 2500 + words * 330));
}
