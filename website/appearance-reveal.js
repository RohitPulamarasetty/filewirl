// SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
// SPDX-License-Identifier: Apache-2.0
// Shared by the website and Studio; no persistent animation or rendering loop.
/** @type {ViewTransition | undefined} */
let transition;
let sequence = 0;
/** @type {Animation | undefined} */
let fallbackAnimation;
/** @type {ReturnType<typeof setTimeout> | undefined} */
let fallbackTimer;
/** @param {() => void} update @param {HTMLElement} control @param {{forceFallback?: boolean}} options */
export async function revealAppearance(
  update,
  control,
  { forceFallback = false } = {},
) {
  const ticket = ++sequence;
  const previous = transition;
  transition = undefined;
  previous?.skipTransition();
  clearTimeout(fallbackTimer);
  fallbackAnimation?.cancel();
  fallbackAnimation = undefined;
  const root = document.documentElement;
  root.classList.remove("appearance-changing", "appearance-capturing");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduced) {
    update();
    return;
  }
  if (forceFallback || !document.startViewTransition) {
    root.classList.add("appearance-changing", "appearance-capturing");
    update();
    // One coordinated surface fade avoids nested inherited-colour transitions.
    // A deadline also settles throttled native animation clocks.
    fallbackAnimation = root.animate(
      { opacity: [0.86, 1] },
      { duration: 350, easing: "ease-out" },
    );
    fallbackTimer = setTimeout(() => {
      if (ticket !== sequence) return;
      fallbackAnimation?.cancel();
      fallbackAnimation = undefined;
      root.classList.remove("appearance-changing", "appearance-capturing");
    }, 400);
    return;
  }
  const rect = control.getBoundingClientRect();
  const x = rect.left + rect.width / 2,
    y = rect.top + rect.height / 2;
  const radius = Math.hypot(
    Math.max(x, innerWidth - x),
    Math.max(y, innerHeight - y),
  );
  const current = document.startViewTransition(() => {
    if (ticket !== sequence) return;
    root.classList.add("appearance-capturing");
    update();
  });
  transition = current;
  try {
    await current.ready;
    if (transition !== current) return;
    await root.animate(
      {
        clipPath: [
          `circle(0px at ${x}px ${y}px)`,
          `circle(${radius}px at ${x}px ${y}px)`,
        ],
      },
      {
        duration: 480,
        easing: "cubic-bezier(.22,.68,0,1)",
        pseudoElement: "::view-transition-new(root)",
      },
    ).finished;
  } catch {
    /* A superseding transition or hidden document may skip capture. */
  } finally {
    await current.finished.catch(() => {});
    if (transition === current) {
      root.classList.remove("appearance-capturing");
      transition = undefined;
    }
  }
}
