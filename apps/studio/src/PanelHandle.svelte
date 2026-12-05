<script lang="ts">
  let {
    label,
    value = $bindable(240),
    min = 180,
    max = 360,
    initial = 240,
    reverse = false,
    storageKey,
  }: {
    label: string;
    value?: number;
    min?: number;
    max?: number;
    initial?: number;
    reverse?: boolean;
    storageKey: string;
  } = $props();
  import { onMount } from "svelte";
  let dragging = $state(false);
  const clamp = (n: number) => Math.max(min, Math.min(max, n));
  function save() {
    try {
      localStorage.setItem(storageKey, String(value));
    } catch {}
  }
  function reset() {
    value = initial;
    save();
  }
  function start(event: PointerEvent) {
    if (event.button !== 0) return;
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    dragging = true;
    const origin = event.clientX,
      width = value;
    const move = (e: PointerEvent) => {
      value = clamp(width + (e.clientX - origin) * (reverse ? -1 : 1));
    };
    const end = () => {
      dragging = false;
      save();
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", end);
      handle.removeEventListener("pointercancel", end);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", end);
    handle.addEventListener("pointercancel", end);
  }
  function key(event: KeyboardEvent) {
    if (event.key === "Home") {
      event.preventDefault();
      reset();
    }
    if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      event.preventDefault();
      value = clamp(
        value + (event.key === "ArrowRight" ? 10 : -10) * (reverse ? -1 : 1),
      );
      save();
    }
  }
  onMount(() => {
    try {
      const saved = Number(localStorage.getItem(storageKey));
      if (saved >= min && saved <= max) value = saved;
    } catch {}
  });
</script>

<!-- Focusable separator / scrollable canvas follows the keyboard interaction pattern. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="panel-handle"
  class:dragging
  role="separator"
  aria-label={label}
  aria-orientation="vertical"
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={value}
  tabindex="0"
  onpointerdown={start}
  onkeydown={key}
  ondblclick={reset}
  title={`${label} · drag or use arrow keys; double-click to reset`}
></div>

<style>
  .panel-handle {
    width: 7px;
    align-self: stretch;
    position: relative;
    cursor: col-resize;
    touch-action: none;
    z-index: 4;
    margin-inline: -3px;
    flex-shrink: 0;
    outline-offset: -2px;
  }
  .panel-handle::after {
    content: "";
    position: absolute;
    inset: 0 2px;
    border-radius: 3px;
    background: transparent;
    transition: background 120ms;
  }
  .panel-handle:hover::after,
  .panel-handle:focus-visible::after,
  .dragging::after {
    background: var(--accent);
  }
  @media (max-width: 1100px) {
    .panel-handle {
      display: none;
    }
  }
</style>
