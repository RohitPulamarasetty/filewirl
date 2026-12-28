/**
 * Brings a finished result into view and keeps it there while what stands above
 * it is still loading. The first sign of the person's own movement ends that.
 */
export function keepInView(node: HTMLElement) {
  const show = () => node.scrollIntoView({ block: "nearest" });
  const size = new ResizeObserver(show);
  size.observe(node.closest("section") ?? node);
  const moves = ["wheel", "touchmove", "pointerdown", "keydown"] as const;
  const stop = () => {
    size.disconnect();
    for (const move of moves) removeEventListener(move, stop, true);
  };
  for (const move of moves) addEventListener(move, stop, { capture: true, passive: true });
  show();
  return { destroy: stop };
}
