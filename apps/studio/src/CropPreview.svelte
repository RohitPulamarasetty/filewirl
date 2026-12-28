<script lang="ts">
  /*
   * The crop box over the original picture. Drag a corner or an edge to resize,
   * drag inside to move, drag anywhere else to draw a new box. A click changes
   * nothing. All values are whole pixels of the original.
   */
  type Rectangle = { x: number; y: number; width: number; height: number };
  type Side = -1 | 0 | 1;
  type Gesture = { pointer: number; previous: Rectangle; x: number; y: number; started: boolean } & (
    | { kind: "draw" }
    | { kind: "move" }
    | { kind: "resize"; sx: Side; sy: Side }
  );
  let {
    source,
    name,
    width,
    height,
    crop,
    disabled,
    onchange,
    aspect = null,
  } = $props<{
    aspect?: [number, number] | null;
    source: string;
    name: string;
    width: number;
    height: number;
    crop: Rectangle;
    disabled: boolean;
    onchange: (crop: Rectangle) => void;
  }>();
  let svg: SVGSVGElement | undefined = $state();
  let gesture = $state<Gesture | null>(null);
  let cursor = $state("crosshair");
  /** Picture pixels in one screen pixel, so handles keep their size at any scale. */
  let unit = $state(1);
  $effect(() => {
    if (disabled) gesture = null;
  });
  $effect(() => {
    if (!svg) return;
    void [width, height];
    const measure = () => {
      const scale = svg?.getScreenCTM()?.a;
      if (scale) unit = 1 / scale;
    };
    const observer = new ResizeObserver(measure);
    observer.observe(svg);
    measure();
    return () => observer.disconnect();
  });
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
  const whole = $derived(crop.x <= 0 && crop.y <= 0 && crop.width >= width && crop.height >= height);
  // A locked shape is resized from its corners only.
  const handles = $derived(
    ([[-1, -1], [1, -1], [1, 1], [-1, 1], [0, -1], [1, 0], [0, 1], [-1, 0]] as [Side, Side][])
      .filter(([sx, sy]) => !aspect || (sx !== 0 && sy !== 0))
      .map(([sx, sy]) => ({ sx, sy, x: crop.x + (crop.width * (sx + 1)) / 2, y: crop.y + (crop.height * (sy + 1)) / 2 })),
  );
  function point(event: PointerEvent) {
    const matrix = svg?.getScreenCTM();
    if (!matrix) return null;
    const local = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    return { x: Math.round(local.x), y: Math.round(local.y) };
  }
  /** The handle or edge under a point. On a small box the reach shrinks, so its middle can still be dragged. */
  function side(at: { x: number; y: number }): [Side, Side] | null {
    const rx = Math.min(12 * unit, crop.width / 3), ry = Math.min(12 * unit, crop.height / 3);
    const reach = 12 * unit, right = crop.x + crop.width, bottom = crop.y + crop.height;
    if (at.x < crop.x - reach || at.x > right + reach || at.y < crop.y - reach || at.y > bottom + reach) return null;
    const sx: Side = at.x <= crop.x + rx ? -1 : at.x >= right - rx ? 1 : 0;
    const sy: Side = at.y <= crop.y + ry ? -1 : at.y >= bottom - ry ? 1 : 0;
    return (sx || sy) && (!aspect || (sx && sy)) ? [sx, sy] : null;
  }
  const inside = (at: { x: number; y: number }) =>
    at.x >= crop.x && at.y >= crop.y && at.x < crop.x + crop.width && at.y < crop.y + crop.height;
  function cursorFor(at: { x: number; y: number }) {
    const s = side(at);
    if (s) return s[0] === 0 ? "ns-resize" : s[1] === 0 ? "ew-resize" : s[0] === s[1] ? "nwse-resize" : "nesw-resize";
    return inside(at) && !whole ? "move" : "crosshair";
  }
  function start(event: PointerEvent) {
    if (disabled || !event.isPrimary || event.button !== 0) return;
    const at = point(event);
    if (!at) return;
    const s = side(at);
    if (!s && (at.x < 0 || at.y < 0 || at.x >= width || at.y >= height)) return;
    event.preventDefault();
    svg!.focus({ preventScroll: true });
    svg!.setPointerCapture(event.pointerId);
    const base = { pointer: event.pointerId, previous: { ...crop }, ...at, started: false };
    gesture = s
      ? { ...base, kind: "resize", sx: s[0], sy: s[1] }
      : { ...base, kind: inside(at) && !whole ? "move" : "draw" };
  }
  /** A box from a fixed corner towards the pointer, kept to the shape and inside the picture. */
  function shaped(ax: number, ay: number, x: number, y: number, dx: Side, dy: Side): Rectangle | null {
    const [w, h] = aspect!;
    const limit = Math.floor(Math.min((dx < 0 ? ax : width - ax) / w, (dy < 0 ? ay : height - ay) / h));
    if (limit < 1) return null;
    const wanted = Math.round(Math.max(((x - ax) * dx) / w, ((y - ay) * dy) / h));
    const units = clamp(wanted, 1, limit);
    return { x: dx < 0 ? ax - units * w : ax, y: dy < 0 ? ay - units * h : ay, width: units * w, height: units * h };
  }
  function move(event: PointerEvent) {
    const at = point(event);
    if (!at) return;
    if (!gesture) {
      if (!disabled) cursor = cursorFor(at);
      return;
    }
    if (disabled || gesture.pointer !== event.pointerId) return;
    // A press that hardly moves is a click, and a click is not a crop.
    if (!gesture.started) {
      if (Math.hypot(at.x - gesture.x, at.y - gesture.y) < 4 * unit) return;
      gesture.started = true;
    }
    const p = gesture.previous, x = clamp(at.x, 0, width), y = clamp(at.y, 0, height);
    if (gesture.kind === "move") {
      onchange({ ...p, x: clamp(p.x + at.x - gesture.x, 0, Math.max(0, width - p.width)), y: clamp(p.y + at.y - gesture.y, 0, Math.max(0, height - p.height)) });
      return;
    }
    if (gesture.kind === "draw") {
      const ax = clamp(gesture.x, 0, width), ay = clamp(gesture.y, 0, height);
      if (aspect) {
        const next = shaped(ax, ay, x, y, x < ax ? -1 : 1, y < ay ? -1 : 1);
        if (next) onchange(next);
        return;
      }
      const left = Math.min(ax, x, width - 1), top = Math.min(ay, y, height - 1);
      onchange({ x: left, y: top, width: Math.max(1, Math.max(ax, x) - left), height: Math.max(1, Math.max(ay, y) - top) });
      return;
    }
    const { sx, sy } = gesture, right = p.x + p.width, bottom = p.y + p.height;
    // The pointer rarely starts exactly on the edge; keep that distance.
    const ex = clamp(at.x + (sx < 0 ? p.x : right) - gesture.x, 0, width);
    const ey = clamp(at.y + (sy < 0 ? p.y : bottom) - gesture.y, 0, height);
    if (aspect) {
      const next = shaped(sx < 0 ? right : p.x, sy < 0 ? bottom : p.y, ex, ey, sx, sy);
      if (next) onchange(next);
      return;
    }
    const left = sx < 0 ? Math.min(ex, right - 1) : p.x, top = sy < 0 ? Math.min(ey, bottom - 1) : p.y;
    onchange({
      x: left,
      y: top,
      width: (sx > 0 ? Math.max(ex, p.x + 1) : right) - left,
      height: (sy > 0 ? Math.max(ey, p.y + 1) : bottom) - top,
    });
  }
  function end(event: PointerEvent) {
    if (gesture?.pointer !== event.pointerId) return;
    move(event);
    gesture = null;
  }
  function undo() {
    if (gesture?.started) onchange(gesture.previous);
    gesture = null;
  }
  function keys(event: KeyboardEvent) {
    if (event.key === "Escape" && gesture) {
      event.preventDefault();
      event.stopPropagation();
      undo();
      return;
    }
    if (disabled || gesture || event.ctrlKey || event.metaKey || event.altKey) return;
    const step = event.shiftKey ? 10 : 1;
    const by = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[event.key];
    if (!by) return;
    event.preventDefault();
    onchange({ ...crop, x: clamp(crop.x + by[0], 0, Math.max(0, width - crop.width)), y: clamp(crop.y + by[1], 0, Math.max(0, height - crop.height)) });
  }
</script>

<!-- A drawing surface: the pixel fields in the settings are its non-pointer alternative. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<svg
  bind:this={svg}
  class="crop-overlay crop-box"
  style:cursor={disabled ? "default" : cursor}
  viewBox={`0 0 ${width} ${height}`}
  role="application"
  tabindex="0"
  aria-label={`Crop of ${name}: ${crop.width} by ${crop.height} pixels at ${crop.x}, ${crop.y}. Drag to change it, or use the arrow keys to move it.`}
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={(e) => { if (gesture?.pointer === e.pointerId) undo(); }}
  onkeydown={keys}
>
  <image href={source} {width} {height} preserveAspectRatio="none" />
  <path fill="#0009" fill-rule="evenodd" d={`M0 0h${width}v${height}h${-width}zM${crop.x} ${crop.y}h${crop.width}v${crop.height}h${-crop.width}z`} />
  <path
    d={`M${crop.x + crop.width / 3} ${crop.y}v${crop.height}M${crop.x + (crop.width * 2) / 3} ${crop.y}v${crop.height}M${crop.x} ${crop.y + crop.height / 3}h${crop.width}M${crop.x} ${crop.y + (crop.height * 2) / 3}h${crop.width}`}
    stroke="#fff8"
    stroke-width=".5"
    vector-effect="non-scaling-stroke"
  />
  <rect x={crop.x} y={crop.y} width={crop.width} height={crop.height} fill="none" stroke="#0008" stroke-width="3.5" vector-effect="non-scaling-stroke" />
  <rect x={crop.x} y={crop.y} width={crop.width} height={crop.height} fill="none" stroke="white" stroke-width="1.5" vector-effect="non-scaling-stroke" />
  {#each handles as h}
    <rect x={h.x - 5 * unit} y={h.y - 5 * unit} width={10 * unit} height={10 * unit} rx={2.5 * unit} fill="white" stroke="#0009" stroke-width="1" vector-effect="non-scaling-stroke" />
  {/each}
</svg>
