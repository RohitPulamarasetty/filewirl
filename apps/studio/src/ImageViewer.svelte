<script lang="ts">
  import { onMount, tick } from "svelte";
  import { watchSize } from "./watchSize";
  import { clampPreviewZoom } from "./previewZoom";
  import { requestDetail } from "./previewClient";
  type Size = { width: number; height: number };
  let {
    source,
    name,
    zoom = $bindable("fit"),
    pan = $bindable({ x: 0.5, y: 0.5 }),
    onfit,
    comparisonSource,
    split = $bindable(50),
    id,
    size,
    drawnAs,
    comparisonId,
    comparisonSize,
  }: {
    source: string;
    name: string;
    zoom?: string;
    pan?: { x: number; y: number };
    onfit?: (percent: number) => void;
    comparisonSource?: string;
    /** How much of the comparison shows, in percent from the right. */
    split?: number;
    /** With its true size, lets the actual pixels be shown when zoomed in. */
    id?: string | null;
    size?: Size;
    /** The size it is drawn at, when it stands beside a picture of another size. */
    drawnAs?: Size;
    comparisonId?: string | null;
    comparisonSize?: Size;
  } = $props();
  let viewport: HTMLDivElement;
  let width = $state(1),
    height = $state(1),
    previewWidth = $state(1),
    previewHeight = $state(1),
    dragging = $state(false);
  let dragPointer: number | undefined;
  let scrollTarget: { x: number; y: number } | undefined;
  /** Percentages count the picture's own pixels, not those of its smaller preview. */
  const shape = $derived(drawnAs ?? size);
  const naturalWidth = $derived(shape?.width ?? previewWidth),
    naturalHeight = $derived(shape?.height ?? previewHeight);
  const fit = $derived(
    Math.min(1, width / naturalWidth, height / naturalHeight),
  );
  const scale = $derived(zoom === "fit" ? fit : Number(zoom) / 100);
  const imageWidth = $derived(naturalWidth * scale),
    imageHeight = $derived(naturalHeight * scale);
  function loaded(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    previewWidth = img.naturalWidth;
    previewHeight = img.naturalHeight;
  }
  function center() {
    pan = { x: 0.5, y: 0.5 };
  }
  function publish() {
    if (!viewport) return;
    const x = viewport.scrollWidth - viewport.clientWidth,
      y = viewport.scrollHeight - viewport.clientHeight;
    if (scrollTarget && Math.abs(viewport.scrollLeft - scrollTarget.x) <= 1 &&
        Math.abs(viewport.scrollTop - scrollTarget.y) <= 1) return;
    scrollTarget = undefined;
    const next = {
      x: x ? Math.max(0, Math.min(1, viewport.scrollLeft / x)) : pan.x,
      y: y ? Math.max(0, Math.min(1, viewport.scrollTop / y)) : pan.y,
    };
    if (Math.abs(next.x - pan.x) > 0.002 || Math.abs(next.y - pan.y) > 0.002)
      pan = next;
  }
  async function wheel(e: WheelEvent) {
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    const box = viewport.getBoundingClientRect(),
      x = e.clientX - box.left,
      y = e.clientY - box.top;
    const old = scale,
      px = viewport.scrollLeft + x - Math.max(0, (width - imageWidth) / 2),
      py = viewport.scrollTop + y - Math.max(0, (height - imageHeight) / 2);
    if (old <= 0) return;
    const percent = clampPreviewZoom(old * 100 * Math.exp(-e.deltaY * 0.005));
    const next = percent / 100;
    const canvas = viewport;
    zoom = String(percent);
    await tick();
    if (!canvas.isConnected || zoom !== String(percent)) return;
    scrollTarget = undefined;
    viewport.scrollLeft =
      (px * next) / old - x + Math.max(0, (width - naturalWidth * next) / 2);
    viewport.scrollTop =
      (py * next) / old - y + Math.max(0, (height - naturalHeight * next) / 2);
    publish();
  }
  function keys(e: KeyboardEvent) {
    // Modified +/−/0 belong to application-wide interface scale, never the canvas.
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [-60, 0],
      ArrowRight: [60, 0],
      ArrowUp: [0, -60],
      ArrowDown: [0, 60],
    };
    if (moves[e.key]) {
      e.preventDefault();
      viewport.scrollBy({ left: moves[e.key][0], top: moves[e.key][1] });
      publish();
    }
    if (["+", "=", "-", "0", "1"].includes(e.key)) {
      e.preventDefault();
      zoom =
        e.key === "0"
          ? "fit"
          : e.key === "1"
            ? "100"
            : String(clampPreviewZoom(scale * 100 + (e.key === "-" ? -10 : 10)));
      if (e.key === "0" || e.key === "1") center();
    }
  }
  function start(e: PointerEvent) {
    if (e.button !== 0 || dragPointer !== undefined) return;
    const target = e.target as HTMLElement;
    if (target.closest("button")) return;
    viewport.focus({ preventScroll: true });
    viewport.setPointerCapture(e.pointerId);
    dragPointer = e.pointerId;
    dragging = true;
    const x = e.clientX,
      y = e.clientY,
      left = viewport.scrollLeft,
      top = viewport.scrollTop;
    const move = (p: PointerEvent) => {
      if (p.pointerId !== dragPointer) return;
      viewport.scrollLeft = left + x - p.clientX;
      viewport.scrollTop = top + y - p.clientY;
      publish();
    };
    const end = (event: PointerEvent) => {
      if (event.pointerId !== dragPointer) return;
      dragPointer = undefined;
      dragging = false;
      viewport.removeEventListener("pointermove", move);
      viewport.removeEventListener("lostpointercapture", end);
    };
    viewport.addEventListener("pointermove", move);
    viewport.addEventListener("lostpointercapture", end);
  }
  $effect(() => {
    const x = pan.x,
      y = pan.y;
    imageWidth;
    imageHeight;
    width;
    height;
    void tick().then(() => {
      if (!viewport?.isConnected) return;
      scrollTarget = {
        x: (viewport.scrollWidth - viewport.clientWidth) * x,
        y: (viewport.scrollHeight - viewport.clientHeight) * y,
      };
      viewport.scrollTo({ left: scrollTarget.x, top: scrollTarget.y });
    });
  });

  // Actual pixels ---------------------------------------------------------------
  type Tile = { of: string; src: string; x: number; y: number; width: number; height: number };
  let tiles = $state.raw<Partial<Record<"source" | "comparison", Tile>>>({});
  /** The part of the picture in view, once that is finer than the preview. */
  function part(real: Size): { x: number; y: number; width: number; height: number } | null {
    const own = (real.width / naturalWidth) / scale; // its pixels for each one on screen
    if (imageWidth * Math.min(2, window.devicePixelRatio || 1) <= previewWidth * 1.05 || previewWidth >= real.width) return null;
    const left = viewport.scrollLeft - Math.max(0, (width - imageWidth) / 2), top = viewport.scrollTop - Math.max(0, (height - imageHeight) / 2);
    const x = Math.max(0, Math.floor(left * own)), y = Math.max(0, Math.floor(top * own));
    const w = Math.min(real.width - x, Math.ceil((Math.min(left, 0) + width) * own) + 1), h = Math.min(real.height - y, Math.ceil((Math.min(top, 0) + height) * own) + 1);
    return w < 1 || h < 1 || w > 2048 || h > 2048 ? null : { x, y, width: w, height: h };
  }
  $effect(() => {
    void [pan.x, pan.y, imageWidth, imageHeight, width, height, previewWidth, source, comparisonSource];
    const asked = [["source", id, size], ["comparison", comparisonSource ? comparisonId : null, comparisonSize]] as const;
    const wait = new AbortController();
    // Wait until the view rests; decoding a large photo takes a moment.
    const timer = setTimeout(async () => {
      for (const [which, of, real] of asked) {
        const area = of && real && viewport?.isConnected ? part(real) : null;
        if (!area) { if (tiles[which]) tiles = { ...tiles, [which]: undefined }; continue; }
        const src = await requestDetail(of!, area, wait.signal);
        if (wait.signal.aborted) return;
        tiles = { ...tiles, [which]: src ? { of: of!, src, ...area } : undefined };
      }
    }, 140);
    return () => { clearTimeout(timer); wait.abort(); };
  });
  function place(tile: Tile, real: Size) {
    const by = (naturalWidth / real.width) * scale, down = (naturalHeight / real.height) * scale;
    const x = Math.max(0, (width - imageWidth) / 2) + tile.x * by, y = Math.max(0, (height - imageHeight) / 2) + tile.y * down;
    return `left:${x}px;top:${y}px;width:${tile.width * by}px;height:${tile.height * down}px;image-rendering:${by >= 3 ? "pixelated" : "auto"}`;
  }

  /** The divider follows the pointer from anywhere along its line. */
  function divide(e: PointerEvent) {
    const line = e.currentTarget as HTMLElement;
    if (e.type === "pointerdown") {
      if (e.button !== 0) return;
      e.stopPropagation();
      e.preventDefault();
      line.focus({ preventScroll: true });
      line.setPointerCapture(e.pointerId);
    } else if (!line.hasPointerCapture(e.pointerId)) return;
    const from = viewport.getBoundingClientRect().left - viewport.scrollLeft + Math.max(0, (width - imageWidth) / 2);
    split = Math.round(100 - Math.max(0, Math.min(100, ((e.clientX - from) / imageWidth) * 100)));
  }
  /** From the keyboard it is a slider: how much of the original shows. */
  function divideKeys(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const by: Record<string, number> = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 10, PageDown: -10, Home: -100, End: 100 };
    if (!(e.key in by)) return;
    e.preventDefault();
    e.stopPropagation();
    split = Math.max(0, Math.min(100, split - by[e.key] * (e.shiftKey && Math.abs(by[e.key]) === 1 ? 10 : 1)));
  }
  $effect(() => {
    onfit?.(Math.round(fit * 100));
  });
  onMount(() => {
    const stop = watchSize(viewport, (w, h) => {
      width = w;
      height = h;
    });
    viewport.addEventListener("wheel", wheel, { passive: false });
    return () => {
      stop();
      viewport.removeEventListener("wheel", wheel);
    };
  });
</script>

<!-- Focusable separator / scrollable canvas follows the keyboard interaction pattern. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="preview-viewport"
  class:dragging
  bind:this={viewport}
  role="region"
  aria-label={`${name} canvas`}
  tabindex="0"
  onkeydown={keys}
  onpointerdown={start}
  onscroll={publish}
>
  <div
    class="preview-canvas"
    style:width={`${Math.max(width, imageWidth)}px`}
    style:height={`${Math.max(height, imageHeight)}px`}
  >
    <img
      src={source}
      alt={name}
      draggable="false"
      class="zoom-image"
      style={`width:${imageWidth}px;height:${imageHeight}px;max-width:none;max-height:none`}
      onload={loaded}
    />
    {#if tiles.source && tiles.source.of === id && size}<img class="detail" src={tiles.source.src} alt="" draggable="false" style={place(tiles.source, size)} />{/if}
    {#if comparisonSource}<img
        src={comparisonSource}
        alt={`Edited comparison of ${name}`}
        draggable="false"
        class="zoom-image wipe-overlay"
        style={`width:${imageWidth}px;height:${imageHeight}px;max-width:none;max-height:none;clip-path:inset(0 0 0 ${100 - split}%)`}
      />
      {#if tiles.comparison && tiles.comparison.of === comparisonId && comparisonSize}<div class="detail" style={`left:${Math.max(0, (width - imageWidth) / 2)}px;top:${Math.max(0, (height - imageHeight) / 2)}px;width:${imageWidth}px;height:${imageHeight}px;clip-path:inset(0 0 0 ${100 - split}%)`}><img class="detail" src={tiles.comparison.src} alt="" draggable="false" style={`${place(tiles.comparison, comparisonSize)};margin:${-Math.max(0, (height - imageHeight) / 2)}px 0 0 ${-Math.max(0, (width - imageWidth) / 2)}px`} /></div>{/if}
      <div
        class="wipe-line"
        style={`left:calc(50% + ${(0.5 - split / 100) * imageWidth}px);height:${imageHeight}px`}
        role="slider"
        tabindex="0"
        aria-label="Divider"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={100 - split}
        aria-valuetext={`${100 - split}% original, ${split}% edited`}
        onkeydown={divideKeys}
        onpointerdown={divide}
        onpointermove={divide}
      ></div>{/if}
    {#if zoom !== "fit"}<button
        class="pan-control"
        onclick={center}
        onkeydown={keys}
        aria-label={`Centre ${name} preview; arrow keys pan`}
        title="Centre preview. Arrow keys pan; +/− zoom; 0 fits; 1 shows the actual size."
      >
        Centre
      </button>{/if}
  </div>
</div>

<style>
  .preview-viewport {
    width: 100%;
    height: 100%;
    min-height: 0;
    min-width: 0;
    overflow: auto;
    overscroll-behavior: contain;
    cursor: grab;
    touch-action: none;
    /* A drag here moves the picture or the divider; it must never select. */
    user-select: none;
  }
  .preview-viewport.dragging {
    cursor: grabbing;
  }
  .preview-canvas {
    position: relative;
  }
  .wipe-line {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    width: 2px;
    background: var(--accent);
    box-shadow: 0 0 0 1px #0003;
    cursor: ew-resize;
    touch-action: none;
  }
  /* Wide enough to take hold of, with a knob that stays in the middle of the view. */
  .wipe-line::before {
    content: "";
    position: absolute;
    inset: 0 -14px;
  }
  /* The knob shows the focus; a ring around the whole line would hide the edge being compared. */
  .preview-canvas .wipe-line[role="slider"]:focus-visible { outline: none; }
  .wipe-line:focus-visible::after { outline: 3px solid var(--accent); outline-offset: 5px; }
  .wipe-line::after {
    content: "";
    position: absolute;
    top: 50%;
    left: 50%;
    width: 22px;
    height: 22px;
    translate: -50% -50%;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 3px #fff, 0 1px 6px #0006;
  }
  .detail {
    position: absolute;
    max-width: none;
    max-height: none;
    pointer-events: none;
  }
  .zoom-image {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    pointer-events: none;
  }
  .pan-control {
    position: sticky;
    display: block;
    top: 10px;
    left: 10px;
    padding: 6px 10px;
    border: 1px solid var(--line);
    border-radius: 7px;
    color: var(--ink);
    background: var(--paper);
    font-size: 11px;
  }
</style>
