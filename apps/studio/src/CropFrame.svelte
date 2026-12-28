<!--
  A frame over a picture that marks what a crop keeps. Edges and corners drag;
  each edge is also a slider for the arrow keys. Works in fractions of the
  picture, so the page decides what a unit is.
-->
<script lang="ts">
  export type Edges = { top: number; right: number; bottom: number; left: number };
  type Side = keyof Edges;
  let {
    edges,
    stepX,
    stepY,
    describe,
    of = "",
    disabled = false,
    onchange,
  }: {
    /** How much each edge cuts off, 0 to 1. */
    edges: Edges;
    /** One arrow-key press, as a fraction of the width and height. */
    stepX: number;
    stepY: number;
    /** The amount cut from an edge in the page's own unit, such as "12 mm". */
    describe: (side: Side) => string;
    /** What the frame is on, such as " of page 2", when several are in view. */
    of?: string;
    disabled?: boolean;
    onchange: (next: Edges) => void;
  } = $props();

  /** The least a crop may keep of either side. */
  const LEAST = 0.04;
  let frame = $state<HTMLDivElement>();
  const sides: Side[] = ["top", "right", "bottom", "left"];
  const corners: [Side, Side][] = [["top", "left"], ["top", "right"], ["bottom", "right"], ["bottom", "left"]];
  const opposite: Record<Side, Side> = { top: "bottom", bottom: "top", left: "right", right: "left" };
  const across = (side: Side) => side === "left" || side === "right";
  const cut = $derived(sides.some((side) => edges[side] > 0));
  const limit = (from: Edges, side: Side, value: number) => Math.min(Math.max(0, 1 - LEAST - from[opposite[side]]), Math.max(0, value));

  let drag: { sides: Side[]; x: number; y: number; from: Edges } | null = null;
  function down(e: PointerEvent, moved: Side[]) {
    if (disabled || e.button !== 0) return;
    drag = { sides: moved, x: e.clientX, y: e.clientY, from: { ...edges } };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    e.stopPropagation();
  }
  function move(e: PointerEvent) {
    if (!drag || !frame) return;
    const box = frame.getBoundingClientRect();
    let [dx, dy] = [(e.clientX - drag.x) / box.width, (e.clientY - drag.y) / box.height];
    const next = { ...drag.from };
    if (drag.sides.length === 4) {
      // The whole frame moves and keeps its size.
      dx = Math.max(-drag.from.left, Math.min(drag.from.right, dx));
      dy = Math.max(-drag.from.top, Math.min(drag.from.bottom, dy));
    }
    for (const side of drag.sides) {
      const by = side === "left" ? dx : side === "right" ? -dx : side === "top" ? dy : -dy;
      next[side] = drag.sides.length === 4 ? drag.from[side] + by : limit(drag.from, side, drag.from[side] + by);
    }
    onchange(next);
  }
  const up = () => (drag = null);
  function key(e: KeyboardEvent, side: Side) {
    const by = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] }[e.key];
    if (disabled || (!by && e.key !== "Home")) return;
    e.preventDefault();
    if (!by) return onchange({ ...edges, [side]: 0 });
    // Arrows move the edge the way they point.
    const along = across(side) ? by[0] : by[1];
    if (!along) return;
    const inward = side === "left" || side === "top" ? along : -along;
    onchange({ ...edges, [side]: limit(edges, side, edges[side] + inward * (across(side) ? stepX : stepY) * (e.shiftKey ? 10 : 1)) });
  }
  const pct = (v: number) => `${v * 100}%`;
</script>

<div class="crop-frame" class:cut class:disabled bind:this={frame} role="group" aria-label={`Crop frame${of}`}>
  <!-- svelte-ignore a11y_no_static_element_interactions: the four edge sliders are the keyboard route -->
  <div class="crop-keep" style:top={pct(edges.top)} style:right={pct(edges.right)} style:bottom={pct(edges.bottom)} style:left={pct(edges.left)}
    onpointerdown={(e) => down(e, sides)} onpointermove={move} onpointerup={up} onpointercancel={up}>
    {#each sides as side (side)}
      <div class="crop-edge {side}" role="slider" tabindex={disabled ? -1 : 0} aria-label={`Crop from the ${side}${of}`} aria-orientation={across(side) ? "horizontal" : "vertical"}
        aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(edges[side] * 100)} aria-valuetext={describe(side)} aria-disabled={disabled}
        onpointerdown={(e) => down(e, [side])} onpointermove={move} onpointerup={up} onpointercancel={up} onkeydown={(e) => key(e, side)}></div>
    {/each}
    {#each corners as pair}
      <div class="crop-corner {pair.join(' ')}" aria-hidden="true" onpointerdown={(e) => down(e, pair)} onpointermove={move} onpointerup={up} onpointercancel={up}></div>
    {/each}
  </div>
</div>

<style>
  .crop-frame { position: absolute; inset: 0; overflow: hidden; pointer-events: none; }
  /* The shadow dims everything the crop leaves out. */
  .crop-keep { position: absolute; box-shadow: 0 0 0 9999px rgb(8 11 26 / .55); outline: 2px solid var(--fw-accent); outline-offset: -2px; }
  .cut .crop-keep { pointer-events: auto; cursor: move; touch-action: none; }
  .crop-edge, .crop-corner { position: absolute; pointer-events: auto; touch-action: none; }
  .crop-edge::after { content: ""; position: absolute; inset: 0; margin: auto; border-radius: 4px; background: #fff; box-shadow: 0 0 0 1.5px var(--fw-accent), 0 1px 4px rgb(0 0 0 / .35); }
  .crop-edge:is(.top, .bottom) { left: 14px; right: 14px; height: 16px; cursor: ns-resize; }
  .crop-edge:is(.left, .right) { top: 14px; bottom: 14px; width: 16px; cursor: ew-resize; }
  .crop-edge:is(.top, .bottom)::after { width: 34px; height: 7px; }
  .crop-edge:is(.left, .right)::after { width: 7px; height: 34px; }
  .crop-edge.top { top: 0; } .crop-edge.bottom { bottom: 0; } .crop-edge.left { left: 0; } .crop-edge.right { right: 0; }
  .crop-edge:focus-visible { outline: none !important; box-shadow: none !important; }
  .crop-edge:focus-visible::after { background: var(--fill); box-shadow: 0 0 0 2px #fff, 0 0 0 4px var(--fw-accent); }
  .crop-corner { width: 16px; height: 16px; border: 4px solid #fff; filter: drop-shadow(0 0 1px var(--fw-accent)) drop-shadow(0 1px 2px rgb(0 0 0 / .4)); }
  .crop-corner.top { top: 0; border-bottom: 0; } .crop-corner.bottom { bottom: 0; border-top: 0; }
  .crop-corner.left { left: 0; border-right: 0; } .crop-corner.right { right: 0; border-left: 0; }
  .crop-corner:is(.top.left, .bottom.right) { cursor: nwse-resize; }
  .crop-corner:is(.top.right, .bottom.left) { cursor: nesw-resize; }
  .disabled :is(.crop-keep, .crop-edge, .crop-corner) { pointer-events: none; }
</style>
