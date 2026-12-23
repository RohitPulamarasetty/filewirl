<!--
  One page with boxes on it. Boxes move by dragging or arrow keys, resize from
  any edge or Shift+arrows, turn from the round handle, and leave with Delete.
  Dragging on empty paper draws: a box, a line or a freehand stroke.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { clampRect, type Point, type Rect } from "./pdfEdit";
  export type StageBox = {
    key: number;
    rect: Rect;
    label: string;
    tone?: string;
    angle?: number;
    /** Resizes in proportion; Shift frees it. */
    keep?: boolean;
    /** Shows the turning handle. */
    turns?: boolean;
  };
  let {
    picture,
    width,
    height,
    label,
    shownWidth,
    boxes,
    selected = null,
    disabled = false,
    shape = "box",
    stroke = { color: "#d02020", width: 1.5 },
    hint,
    onselect,
    onchange,
    onturn,
    ondraw,
    ondelete,
    content,
  }: {
    picture: string | undefined;
    /** The page in points. */
    width: number;
    height: number;
    label: string;
    /** On screen, in CSS pixels; fits the space when left out. */
    shownWidth?: number;
    boxes: StageBox[];
    selected?: number | null;
    disabled?: boolean;
    /** What a drag on empty paper draws. */
    shape?: "box" | "line" | "pen";
    stroke?: { color: string; width: number };
    /** What a drag would mark, such as the words under it. */
    hint?: (from: Point, to: Point) => Rect[];
    onselect?: (key: number | null) => void;
    onchange?: (key: number, rect: Rect) => void;
    onturn?: (key: number, angle: number) => void;
    /** A drag or click on empty paper; a click has no size. */
    ondraw?: (rect: Rect, path: Point[]) => void;
    ondelete?: (key: number) => void;
    content?: Snippet<[StageBox]>;
  } = $props();

  let paper = $state<HTMLDivElement>();
  let path = $state<Point[]>([]);
  type Edge = "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "nw";
  const corners: Edge[] = ["nw", "ne", "se", "sw"];
  const sides: Edge[] = ["n", "e", "s", "w"];
  let drag: { key: number | null; edge: Edge | "turn" | null; x: number; y: number; from: Rect; angle: number } | null = null;
  const drawn = $derived.by((): Rect | null => {
    if (path.length < 2 || shape !== "box") return null;
    const [[ax, ay], [bx, by]] = [path[0], path[path.length - 1]];
    return { x: Math.min(ax, bx), y: Math.min(ay, by), width: Math.abs(ax - bx), height: Math.abs(ay - by) };
  });
  const hinted = $derived(path.length > 1 && hint ? hint(path[0], path[path.length - 1]) : []);

  const at = (e: PointerEvent): Point => {
    const box = paper!.getBoundingClientRect();
    const clamp = (v: number) => Math.min(1, Math.max(0, v));
    return [clamp((e.clientX - box.left) / box.width), clamp((e.clientY - box.top) / box.height)];
  };
  function down(e: PointerEvent) {
    if (disabled || e.button !== 0) return;
    const target = e.target as HTMLElement;
    // Form fields on the page keep their own clicks.
    if (target.closest("input, textarea, select, .stage-field")) return;
    const element = target.closest<HTMLElement>("[data-key]");
    const key = element ? Number(element.dataset.key) : null;
    const [x, y] = at(e);
    const box = boxes.find((b) => b.key === key);
    const handle = target.closest<HTMLElement>(".stage-handle")?.dataset.edge as Edge | "turn" | undefined;
    drag = { key, edge: handle ?? null, x, y, from: box?.rect ?? { x, y, width: 0, height: 0 }, angle: box?.angle ?? 0 };
    if (key !== null) {
      onselect?.(key);
      element!.querySelector<HTMLElement>(".stage-hit")?.focus({ preventScroll: true });
    } else {
      onselect?.(null);
      path = [[x, y]];
    }
    paper!.setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  /** The box after dragging one edge, with the opposite edge held still. */
  function resized(from: Rect, edge: Edge, dx: number, dy: number, angle: number, keep: boolean): Rect {
    // Work in points, along the box's own axes.
    const turn = (angle * Math.PI) / 180;
    const [px, py] = [dx * width, dy * height];
    const across = px * Math.cos(turn) + py * Math.sin(turn);
    const down = -px * Math.sin(turn) + py * Math.cos(turn);
    const [w, h] = [from.width * width, from.height * height];
    const [sx, sy] = [edge.includes("e") ? 1 : edge.includes("w") ? -1 : 0, edge.includes("s") ? 1 : edge.includes("n") ? -1 : 0];
    let nw = Math.max(6, w + sx * across);
    let nh = Math.max(6, h + sy * down);
    if (keep && sx && sy) {
      const scale = Math.max(nw / w, nh / h);
      [nw, nh] = [w * scale, h * scale];
    }
    const [shiftX, shiftY] = [(sx * (nw - w)) / 2, (sy * (nh - h)) / 2];
    const cx = (from.x + from.width / 2) * width + shiftX * Math.cos(turn) - shiftY * Math.sin(turn);
    const cy = (from.y + from.height / 2) * height + shiftX * Math.sin(turn) + shiftY * Math.cos(turn);
    let next = { x: (cx - nw / 2) / width, y: (cy - nh / 2) / height, width: nw / width, height: nh / height };
    if (!angle && (next.x < 0 || next.y < 0 || next.x + next.width > 1 || next.y + next.height > 1)) {
      if (keep) return from.width === next.width ? from : clampedInPlace(from, next, sx, sy);
      const left = Math.max(0, next.x), top = Math.max(0, next.y);
      next = { x: left, y: top, width: Math.min(1, next.x + next.width) - left, height: Math.min(1, next.y + next.height) - top };
    }
    return clampRect(next);
  }
  /** The largest box of the same shape that still fits, from the held corner. */
  function clampedInPlace(from: Rect, next: Rect, sx: number, sy: number): Rect {
    const roomX = sx > 0 ? 1 - from.x : from.x + from.width;
    const roomY = sy > 0 ? 1 - from.y : from.y + from.height;
    const scale = Math.min(1, roomX / next.width, roomY / next.height);
    const w = next.width * scale, h = next.height * scale;
    return { x: sx > 0 ? from.x : from.x + from.width - w, y: sy > 0 ? from.y : from.y + from.height - h, width: w, height: h };
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    let [x, y] = at(e);
    const dx = x - drag.x, dy = y - drag.y;
    if (drag.key === null) {
      if (!ondraw) return;
      if (shape === "pen") {
        const [lx, ly] = path[path.length - 1];
        if (Math.hypot((x - lx) * width, (y - ly) * height) > 0.7) path.push([x, y]);
        return;
      }
      if (shape === "line" && e.shiftKey) {
        // Snap to horizontal, vertical or 45°.
        const angle = (Math.round(Math.atan2(dy * height, dx * width) / (Math.PI / 4)) * Math.PI) / 4;
        const length = Math.hypot(dx * width, dy * height);
        [x, y] = [Math.min(1, Math.max(0, drag.x + (Math.cos(angle) * length) / width)), Math.min(1, Math.max(0, drag.y + (Math.sin(angle) * length) / height))];
      }
      path = [path[0], [x, y]];
      return;
    }
    if (!dx && !dy) return;
    const f = drag.from;
    if (drag.edge === "turn") {
      const angle = (Math.atan2((x - f.x - f.width / 2) * width, -(y - f.y - f.height / 2) * height) * 180) / Math.PI;
      // Whole degrees, catching on every 15 unless Shift is held.
      const near = Math.round(angle / 15) * 15;
      const chosen = !e.shiftKey && Math.abs(angle - near) < 4 ? near : Math.round(angle);
      onturn?.(drag.key, chosen === -180 ? 180 : chosen);
    } else if (drag.edge) onchange?.(drag.key, resized(f, drag.edge, dx, dy, drag.angle, !!boxes.find((b) => b.key === drag!.key)?.keep !== e.shiftKey));
    else onchange?.(drag.key, clampRect({ ...f, x: f.x + dx, y: f.y + dy }));
  }
  function up() {
    if (drag && drag.key === null) {
      const [a, b] = [path[0], path[path.length - 1]];
      ondraw?.({ x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), width: Math.abs(a[0] - b[0]), height: Math.abs(a[1] - b[1]) }, $state.snapshot(path) as Point[]);
    }
    drag = null;
    path = [];
  }
  function abandon() {
    drag = null;
    path = [];
  }
  function keys(e: KeyboardEvent, box: StageBox) {
    if (disabled || e.metaKey || e.ctrlKey) return;
    const step = e.altKey ? 0.002 : 0.01;
    const delta = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (delta) {
      const [dx, dy] = delta;
      const r = box.rect;
      const grown = () => {
        if (!box.keep) return { ...r, width: Math.min(r.width + dx, 1 - r.x), height: Math.min(r.height + dy, 1 - r.y) };
        const scale = Math.max(0.05, Math.min(1 + (dx + dy) / r.width, (1 - r.x) / r.width, (1 - r.y) / r.height));
        return { ...r, width: r.width * scale, height: r.height * scale };
      };
      onchange?.(box.key, clampRect(e.shiftKey ? grown() : { ...r, x: r.x + dx, y: r.y + dy }));
    } else if ((e.key === "Delete" || e.key === "Backspace") && ondelete) ondelete(box.key);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  const pct = (v: number) => `${v * 100}%`;
  const line = (points: Point[]) => points.map(([x, y]) => `${x * width},${y * height}`).join(" ");
</script>

<div class="stage" style:--ratio={width / height}>
  <!-- Pointer drawing has keyboard equivalents: the Add buttons and arrow keys. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="stage-paper"
    class:drawing={!!ondraw && !disabled}
    style:width={shownWidth ? `${shownWidth}px` : undefined}
    bind:this={paper}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={abandon}
  >
    {#if picture}<img src={picture} alt={label} draggable="false" />
    {:else}<span class="stage-wait">{picture === undefined ? "Drawing the page…" : "This page couldn't be drawn."}</span>{/if}
    {#each boxes as box (box.key)}
      <div
        class="stage-box"
        class:selected={box.key === selected}
        data-key={box.key}
        data-tone={box.tone}
        style:left={pct(box.rect.x)}
        style:top={pct(box.rect.y)}
        style:width={pct(box.rect.width)}
        style:height={pct(box.rect.height)}
        style:transform={box.angle ? `rotate(${box.angle}deg)` : undefined}
      >
        {@render content?.(box)}
        {#if onchange}
          <button type="button" class="stage-hit" aria-label={box.label} aria-pressed={box.key === selected} {disabled} onfocus={() => onselect?.(box.key)} onkeydown={(e) => keys(e, box)}></button>
          {#if box.key === selected && !disabled}
            {#each box.keep ? corners : [...sides, ...corners] as edge (edge)}<span class="stage-handle" data-edge={edge} aria-hidden="true"></span>{/each}
            {#if box.turns && onturn}<span class="stage-handle" data-edge="turn" aria-hidden="true"></span>{/if}
          {/if}
        {/if}
      </div>
    {/each}
    {#if hinted.length}
      {#each hinted as r, i (i)}<div class="stage-hint" style:left={pct(r.x)} style:top={pct(r.y)} style:width={pct(r.width)} style:height={pct(r.height)}></div>{/each}
    {:else if drawn}<div class="stage-drawn" style:left={pct(drawn.x)} style:top={pct(drawn.y)} style:width={pct(drawn.width)} style:height={pct(drawn.height)}></div>
    {:else if path.length > 1}
      <svg class="stage-live" viewBox={`0 0 ${width} ${height}`} aria-hidden="true"><polyline points={line(path)} fill="none" stroke={stroke.color} stroke-width={stroke.width} stroke-linecap="round" stroke-linejoin="round" /></svg>
    {/if}
  </div>
</div>
