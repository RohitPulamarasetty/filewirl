<script lang="ts">
  import { onMount } from "svelte";
  let { source, name, zoom }: { source: string; name: string; zoom: string } =
    $props();
  let viewport: HTMLDivElement;
  let width = $state(1),
    height = $state(1);
  let naturalWidth = $state(1),
    naturalHeight = $state(1);
  let fit = $derived(Math.min(1, width / naturalWidth, height / naturalHeight));
  let scale = $derived(zoom === "fit" ? fit : Number(zoom) / 100);
  let imageWidth = $derived(naturalWidth * scale),
    imageHeight = $derived(naturalHeight * scale);
  function loaded(event: Event) {
    const image = event.currentTarget as HTMLImageElement;
    naturalWidth = image.naturalWidth;
    naturalHeight = image.naturalHeight;
  }
  function center() {
    viewport?.scrollTo({
      left: (viewport.scrollWidth - viewport.clientWidth) / 2,
      top: (viewport.scrollHeight - viewport.clientHeight) / 2,
    });
  }
  function pan(event: KeyboardEvent) {
    const delta: Record<string, [number, number]> = {
      ArrowLeft: [-60, 0],
      ArrowRight: [60, 0],
      ArrowUp: [0, -60],
      ArrowDown: [0, 60],
    };
    const move = delta[event.key];
    if (move) {
      event.preventDefault();
      viewport.scrollBy({ left: move[0], top: move[1] });
    }
  }
  $effect(() => {
    source;
    zoom;
    width;
    height;
    naturalWidth;
    naturalHeight;
    const frame = requestAnimationFrame(center);
    return () => cancelAnimationFrame(frame);
  });
  onMount(() => {
    const observer = new ResizeObserver(([entry]) => {
      width = entry.contentRect.width;
      height = entry.contentRect.height;
    });
    observer.observe(viewport);
    return () => observer.disconnect();
  });
</script>

<div class="preview-viewport" bind:this={viewport}>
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
    {#if zoom !== "fit"}<button
        class="pan-control"
        onclick={center}
        onkeydown={pan}
        aria-label={`Center ${name} preview; arrow keys pan`}
        title="Center preview. Focus here and use arrow keys to pan."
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
  }
  .preview-canvas {
    position: relative;
  }
  .zoom-image {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
  }
  .pan-control {
    position: sticky;
    display: block;
    top: 6px;
    left: 6px;
    padding: 6px 9px;
    border: 1px solid var(--line);
    border-radius: 4px;
    color: var(--ink);
    background: var(--paper);
    font-size: 10px;
    cursor: pointer;
  }
</style>
