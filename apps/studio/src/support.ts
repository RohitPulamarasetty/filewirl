/**
 * The optional support note. Nothing is sent anywhere: the only state
 * is when it may next appear, or that it never should, kept on this computer.
 */
const KEY = "filewirl-support-v1";
const DAY = 86_400_000;
/** Wait after first use, between showings, after Dismiss and after supporting. */
const AFTER = { first: 2, shown: 3, dismissed: 14, supported: 90 } as const;
type State = { never?: boolean; next?: number };

function read(): State | null {
  try {
    const value = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return value && typeof value === "object" ? value : {};
  } catch {
    // Without storage the choice cannot be remembered, so never ask.
    return null;
  }
}
function write(state: State) {
  try {
    localStorage.setItem(KEY, JSON.stringify(state));
    return true;
  } catch {
    return false;
  }
}

/** The first visit only starts the wait. */
export function startSupportWait(now = Date.now()) {
  const state = read();
  if (state && !state.never && typeof state.next !== "number") write({ next: now + AFTER.first * DAY });
}

/** True when the note may be shown now; showing it starts the next wait. */
export function claimSupportNote(now = Date.now()) {
  const state = read();
  if (!state || state.never) return false;
  return typeof state.next === "number" && now >= state.next && write({ next: now + AFTER.shown * DAY });
}

export function postponeSupportNote(reason: "dismissed" | "supported", now = Date.now()) {
  write({ next: now + AFTER[reason] * DAY });
}

export function supportNoteAllowed() {
  const state = read();
  return !!state && !state.never;
}

/** Turning the note back on starts a full wait, so it never appears at once. */
export function allowSupportNote(on: boolean, now = Date.now()) {
  write(on ? { next: now + AFTER.dismissed * DAY } : { never: true });
}

export function silenceSupportNote() {
  write({ never: true });
}
