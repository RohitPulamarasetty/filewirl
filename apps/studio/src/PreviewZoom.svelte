<script lang="ts">
  import { clampPreviewZoom, maxPreviewZoom, minPreviewZoom } from "./previewZoom";
  import { track } from "./controls/track";

  let {
    zoom = $bindable("fit"),
    fitPercent,
    oncenter,
  }: { zoom?: string; fitPercent: number; oncenter: () => void } = $props();

  let editing = $state(false);
  let draft = $state("");
  let changed = false;
  const percent = $derived(zoom === "fit" ? clampPreviewZoom(fitPercent) : Number(zoom));

  function setZoom(value: "fit" | number) {
    zoom = value === "fit" ? value : String(clampPreviewZoom(value));
  }

  function update(event: Event & { currentTarget: HTMLInputElement }) {
    const { value, valueAsNumber } = event.currentTarget;
    changed = true;
    draft = value;
    if (Number.isInteger(valueAsNumber) && valueAsNumber >= minPreviewZoom && valueAsNumber <= maxPreviewZoom) {
      setZoom(valueAsNumber);
    }
  }

  function commit(input: HTMLInputElement) {
    if (changed && draft && Number.isFinite(input.valueAsNumber)) setZoom(input.valueAsNumber);
    editing = false;
  }
</script>

<div class="preview-zoom" role="group" aria-label="Canvas controls">
  <button aria-label="Zoom out" disabled={percent <= minPreviewZoom} onclick={() => setZoom(percent - 10)}>−</button>
  <input aria-label="Preview zoom" type="range" min={minPreviewZoom} max={maxPreviewZoom} step="1" value={percent} style={track(percent, minPreviewZoom, maxPreviewZoom)}
    oninput={(event) => setZoom(event.currentTarget.valueAsNumber)} />
  <label class="zoom-number">
    <input aria-label="Zoom percentage" type="number" min={minPreviewZoom} max={maxPreviewZoom}
      onfocus={(event) => { draft = event.currentTarget.value; changed = false; editing = true; }}
      oninput={update}
      onblur={(event) => commit(event.currentTarget)}
      onkeydown={(event) => { if (event.key === "Enter") event.currentTarget.blur(); }}
      value={editing ? draft : percent} />%
  </label>
  <button aria-label="Zoom in" disabled={percent >= maxPreviewZoom} onclick={() => setZoom(percent + 10)}>+</button>
  <button class:active={zoom === "fit"} aria-pressed={zoom === "fit"} onclick={() => { setZoom("fit"); oncenter(); }}>Fit</button>
  <button aria-pressed={zoom === "100"} onclick={() => { setZoom(100); oncenter(); }} title="Actual size: one pixel of the picture for each on screen">1:1</button>
  <span class="sr-only">Zoomed in, the actual pixels of the file are shown.</span>
</div>
