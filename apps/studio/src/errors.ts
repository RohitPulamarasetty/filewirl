/**
 * The sentence to show when something fails. The native side already words its
 * errors for people; anything else is a fault in Studio, so the detail goes to
 * the console and the person gets a way forward instead of a stack trace.
 */
export function explain(error: unknown): string {
  if (typeof error === "string" && error.trim()) return error;
  console.error(error);
  return "Something went wrong. Your files are unchanged. Try again, and restart Filewirl if it keeps happening.";
}

/**
 * What to say after a run ended early: [error, status]. Pressing Cancel is a
 * choice, so it is reported as a plain status and never as a failure.
 */
export function ended(error: unknown, status: string, stopped = "Stopped. Nothing was saved."): [string, string] {
  if (typeof error === "string" && /(^|: )(Cancelled|This operation was cancelled)\./.test(error)) return ["", stopped];
  return [explain(error), status];
}
