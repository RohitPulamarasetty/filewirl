<script lang="ts">
  import { onMount, tick } from "svelte";
  import { clampPreviewZoom } from "./previewZoom";
  let {
    source,
    name,
    zoom = $bindable("fit"),
    pan = $bindable({ x: 0.5, y: 0.5 }),
    onfit,
    comparisonSource,
    split = 50,
  }: {
    source: string;
    name: string;
    zoom?: string;
    pan?: { x: number; y: number };
    onfit?: (percent: number) => void;
    comparisonSource?: string;
    split?: number;
  } = $props();
  let viewport: HTMLDivElement;
  let width = $state(1),
    height = $state(1),
    naturalWidth = $state(1),
    naturalHeight = $state(1),
    dragging = $state(false);
  let dragPointer: number | undefined;
  let scrollTarget: { x: number; y: number } | undefined;
  const fit = $derived(
    Math.min(1, width / naturalWidth, height / naturalHeight),
  );
  const scale = $derived(zoom === "fit" ? fit : Number(zoom) / 100);
  const imageWidth = $derived(naturalWidth * scale),
    imageHeight = $derived(naturalHeight * scale);
  function loaded(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    naturalWidth = img.naturalWidth;
    naturalHeight = img.naturalHeight;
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
  $effect(() => {
    onfit?.(Math.round(fit * 100));
  });
  onMount(() => {
    const observer = new ResizeObserver(([e]) => {
      width = e.contentRect.width;
      height = e.contentRect.height;
    });
    observer.observe(viewport);
    viewport.addEventListener("wheel", wheel, { passive: false });
    return () => {
      observer.disconnect();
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
    {#if comparisonSource}<img
        src={comparisonSource}
        alt={`Edited comparison of ${name}`}
        draggable="false"
        class="zoom-image"
        style={`width:${imageWidth}px;height:${imageHeight}px;max-width:none;max-height:none;clip-path:inset(0 ${100 - split}% 0 0)`}
      />
      <div
        class="wipe-line"
        style={`left:calc(50% + ${(split / 100 - 0.5) * imageWidth}px);height:${imageHeight}px`}
        aria-hidden="true"
      ></div>{/if}
    {#if zoom !== "fit"}<button
        class="pan-control"
        onclick={center}
        onkeydown={keys}
        aria-label={`Center ${name} preview; arrow keys pan`}
        title="Center preview. Arrow keys pan; +/− zoom; 0 fits; 1 shows actual preview pixels."
      >
        Center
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
  }
  .preview-viewport.dragging {
    cursor: grabbing;
    user-select: none;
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
