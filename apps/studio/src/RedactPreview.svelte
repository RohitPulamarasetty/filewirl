<script module lang="ts">
  export type Area = { x: number; y: number; width: number; height: number };
</script>

<script lang="ts">
  let {
    source,
    name,
    width,
    height,
    areas,
    selected = null,
    style,
    disabled,
    onchange,
    onselect,
  } = $props<{
    source: string;
    name: string;
    width: number;
    height: number;
    areas: Area[];
    selected?: number | null;
    style: "pixelate" | "blur" | "fill";
    disabled: boolean;
    onchange: (areas: Area[]) => void;
    onselect: (index: number | null) => void;
  }>();
  type Gesture =
    | { kind: "draw"; pointer: number; x: number; y: number; index: number; before: Area[] }
    | { kind: "move"; pointer: number; x: number; y: number; index: number; origin: Area; before: Area[] };
  let gesture = $state<Gesture | null>(null);
  $effect(() => {
    if (disabled) gesture = null;
  });
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
  function point(event: PointerEvent, svg: SVGSVGElement) {
    const matrix = svg.getScreenCTM();
    if (!matrix) return null;
    const value = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    return { x: Math.round(value.x), y: Math.round(value.y) };
  }
  function hit(x: number, y: number) {
    for (let i = areas.length - 1; i >= 0; i--) {
      const a = areas[i];
      if (x >= a.x && y >= a.y && x < a.x + a.width && y < a.y + a.height) return i;
    }
    return -1;
  }
  function start(event: PointerEvent) {
    if (disabled || !event.isPrimary || event.button !== 0) return;
    const svg = event.currentTarget as SVGSVGElement,
      at = point(event, svg);
    if (!at || at.x < 0 || at.y < 0 || at.x >= width || at.y >= height) return;
    event.preventDefault();
    svg.focus();
    svg.setPointerCapture(event.pointerId);
    const index = hit(at.x, at.y);
    if (index >= 0) {
      onselect(index);
      gesture = { kind: "move", pointer: event.pointerId, ...at, index, origin: { ...areas[index] }, before: areas };
      return;
    }
    if (areas.length >= 64) return;
    gesture = { kind: "draw", pointer: event.pointerId, ...at, index: areas.length, before: areas };
    onchange([...areas, { x: at.x, y: at.y, width: 1, height: 1 }]);
    onselect(areas.length);
  }
  function move(event: PointerEvent) {
    if (!gesture || gesture.pointer !== event.pointerId) return;
    const at = point(event, event.currentTarget as SVGSVGElement);
    if (!at) return;
    const next = [...areas];
    if (gesture.kind === "draw") {
      const x = clamp(at.x, 0, width),
        y = clamp(at.y, 0, height);
      next[gesture.index] = {
        x: Math.min(gesture.x, x),
        y: Math.min(gesture.y, y),
        width: Math.max(1, Math.abs(gesture.x - x)),
        height: Math.max(1, Math.abs(gesture.y - y)),
      };
    } else {
      const o = gesture.origin;
      next[gesture.index] = {
        ...o,
        x: clamp(o.x + at.x - gesture.x, 0, width - o.width),
        y: clamp(o.y + at.y - gesture.y, 0, height - o.height),
      };
    }
    onchange(next);
  }
  function end(event: PointerEvent) {
    if (!gesture || gesture.pointer !== event.pointerId) return;
    move(event);
    // A click without a drag is not an area.
    if (gesture.kind === "draw") {
      const drawn = areas[gesture.index];
      if (drawn && (drawn.width < 4 || drawn.height < 4)) {
        onchange(areas.filter((_: Area, i: number) => i !== gesture!.index));
        onselect(null);
      }
    }
    gesture = null;
  }
  function cancel(event: PointerEvent) {
    if (gesture?.pointer === event.pointerId) {
      onchange(gesture.before);
      gesture = null;
    }
  }
  function keys(event: KeyboardEvent) {
    if (disabled || selected === null || !areas[selected]) return;
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      onchange(areas.filter((_: Area, i: number) => i !== selected));
      onselect(null);
      return;
    }
    const step = event.shiftKey ? 10 : 1;
    const delta = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[event.key];
    if (!delta) return;
    event.preventDefault();
    const a = areas[selected],
      next = [...areas];
    next[selected] = {
      ...a,
      x: clamp(a.x + delta[0], 0, width - a.width),
      y: clamp(a.y + delta[1], 0, height - a.height),
    };
    onchange(next);
  }
  const stroke = $derived(Math.max(1, Math.round(Math.max(width, height) / 600)));
</script>

<!-- A drawing surface: the settings list and Add area button are its non-pointer alternative. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<svg
  class="crop-overlay redact-overlay"
  viewBox={`0 0 ${width} ${height}`}
  role="application"
  tabindex="0"
  aria-label={`Areas to hide in ${name}: ${areas.length}. Drag on the image to add one; select one and press Delete to remove it, or use the arrow keys to move it.`}
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={cancel}
  onkeydown={keys}
>
  <defs>
    <pattern id="redact-hatch" width="12" height="12" patternUnits="userSpaceOnUse" patternTransform={`rotate(45) scale(${stroke})`}>
      <rect width="12" height="12" fill="#11182799" />
      <path d="M0 0v12" stroke="#fff6" stroke-width="5" />
    </pattern>
  </defs>
  <image href={source} {width} {height} preserveAspectRatio="none" />
  {#each areas as area, i}
    <rect
      x={area.x}
      y={area.y}
      width={area.width}
      height={area.height}
      fill={style === "fill" ? "#000" : "url(#redact-hatch)"}
      class:selected={selected === i}
    />
    <rect
      x={area.x}
      y={area.y}
      width={area.width}
      height={area.height}
      fill="none"
      stroke={selected === i ? "var(--accent, #5b5bf0)" : "#fff"}
      stroke-width={selected === i ? 2.5 : 1.5}
      stroke-dasharray={selected === i ? "" : "6 4"}
      vector-effect="non-scaling-stroke"
    />
  {/each}
</svg>
