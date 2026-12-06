/**
 * The one-time welcome. It is shown on first launch, can be skipped, and can
 * be opened again from Settings. Only "seen" is remembered, on this computer.
 * The key is the one the earlier welcome card used, so people who already
 * dismissed that card are not welcomed twice.
 */
const SEEN = "filewirl-welcomed-v1";

function seen() {
  try {
    return localStorage.getItem(SEEN) === "yes";
  } catch {
    return false;
  }
}

export const onboarding = $state({ seen: seen(), open: false });

/** Opens the welcome on first launch only. */
export function welcomeFirstRun() {
  if (!onboarding.seen) onboarding.open = true;
}

export function showWelcome() {
  onboarding.open = true;
}

export function finishWelcome() {
  onboarding.open = false;
  onboarding.seen = true;
  try {
    localStorage.setItem(SEEN, "yes");
  } catch {
    /* Remembering this is optional. */
  }
}
