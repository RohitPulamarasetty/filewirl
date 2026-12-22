/** Calls back with an element's inner size, now and whenever it changes.
 *  Later sizes wait for the next frame: a view that redraws itself while the
 *  browser is still measuring can change that same size again (a scrollbar
 *  comes or goes), which the browser reports as an error. */
export function watchSize(node: Element, changed: (width: number, height: number) => void) {
  let frame = 0, first = true;
  const observer = new ResizeObserver((entries) => {
    const { width, height } = entries[entries.length - 1].contentRect;
    cancelAnimationFrame(frame);
    if (first) {
      first = false;
      changed(width, height);
    } else frame = requestAnimationFrame(() => changed(width, height));
  });
  observer.observe(node);
  return () => {
    cancelAnimationFrame(frame);
    observer.disconnect();
  };
}
