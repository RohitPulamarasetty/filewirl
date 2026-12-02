// SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
// SPDX-License-Identifier: Apache-2.0
// Shared by the website and Studio; no persistent animation or rendering loop.
/** @type {ViewTransition | undefined} */
let transition;
/** @type {ReturnType<typeof setTimeout> | undefined} */
let fallbackTimer;
/** @param {() => void} update @param {HTMLElement} control */
export async function revealAppearance(update, control) {
  transition?.skipTransition();
  clearTimeout(fallbackTimer);
  const root = document.documentElement;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduced) {
    update();
    return;
  }
  if (!document.startViewTransition) {
    root.classList.add("appearance-changing");
    update();
    fallbackTimer = setTimeout(
      () => root.classList.remove("appearance-changing"),
      500,
    );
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
