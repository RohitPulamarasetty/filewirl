import { untrack } from "svelte";

/** Calls back with an element's inner size, now and whenever it changes.
 *  The first size is read here and later ones wait for the next frame, so nothing
 *  redraws while the browser is still measuring: that can change the same size
 *  again (a scrollbar comes or goes), which the browser reports as an error. */
export function watchSize(node: Element, changed: (width: number, height: number) => void) {
  let frame = 0;
  const style = getComputedStyle(node), px = (value: string) => parseFloat(value) || 0;
  let width = Math.max(0, node.clientWidth - px(style.paddingLeft) - px(style.paddingRight));
  let height = Math.max(0, node.clientHeight - px(style.paddingTop) - px(style.paddingBottom));
  untrack(() => changed(width, height));
  const observer = new ResizeObserver((entries) => {
    const now = entries[entries.length - 1].contentRect;
    cancelAnimationFrame(frame);
    if (Math.abs(now.width - width) < 1 && Math.abs(now.height - height) < 1) return;
    frame = requestAnimationFrame(() => {
      ({ width, height } = now);
      changed(width, height);
    });
  });
  observer.observe(node);
  return () => {
    cancelAnimationFrame(frame);
    observer.disconnect();
  };
}
