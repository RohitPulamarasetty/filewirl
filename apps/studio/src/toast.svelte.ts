/** One notification system for the whole app. Messages are plain language; details stay behind a button. */
export type ToastKind = "success" | "info" | "warning" | "error";
export type Toast = { id: number; kind: ToastKind; title: string; body?: string; key?: string };

let next = 1;
export const toasts = $state<{ items: Toast[] }>({ items: [] });

/** At most this many are shown at once; the oldest make room for new ones. */
const LIMIT = 4;

/**
 * Shows a notification. A repeated `key` replaces the earlier one instead of stacking a copy.
 * Success and info close themselves; warnings and errors stay until dismissed.
 */
export function notify(kind: ToastKind, title: string, body?: string, key?: string): number {
  const items = key ? toasts.items.filter((t) => t.key !== key) : [...toasts.items];
  const id = next++;
  items.push({ id, kind, title, body, key });
  toasts.items = items.slice(-LIMIT);
  return id;
}

export function dismiss(id: number) {
  toasts.items = toasts.items.filter((t) => t.id !== id);
}

/** Milliseconds a toast stays, or 0 when it must be dismissed by the user. Long text stays longer. */
export function lifetime(t: Toast): number {
  if (t.kind === "warning" || t.kind === "error") return 0;
  const words = `${t.title} ${t.body ?? ""}`.trim().split(/\s+/).length;
  return Math.min(12000, Math.max(5000, 2500 + words * 330));
}
