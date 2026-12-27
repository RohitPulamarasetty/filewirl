<!--
  Start and end on one track. Two native range inputs, each reachable and
  adjustable from the keyboard; the parent keeps them from crossing. The pointer
  is handled here: with one input on top of the other, a press on the track
  reached neither, and handles that met could not be pulled apart.
-->
<script lang="ts">
  let {
    min,
    max,
    step,
    start,
    end,
    startLabel,
    endLabel,
    format,
    onstart,
    onend,
    onkey,
    disabled = false,
  }: {
    min: number;
    max: number;
    step: number;
    start: number;
    end: number;
    startLabel: string;
    endLabel: string;
    /** How a position is written and spoken. */
    format: (value: number) => string;
    onstart: (value: number) => void;
    onend: (value: number) => void;
    onkey?: (event: KeyboardEvent, from: number, set: (value: number) => void) => void;
    disabled?: boolean;
  } = $props();
  // The scale ends on a whole step. A native range input never goes past its
  // last whole step, so an end such as 1.45 could not be reached in tenths.
  const top = $derived(Number((min + Math.ceil((max - min) / step - 1e-6) * step).toFixed(4)));
  const shown = (n: number) => (n >= max ? top : n);
  const percent = (n: number) => (top > min ? ((shown(n) - min) / (top - min)) * 100 : 0);
  const thumb = 16;
  let line: HTMLDivElement;
  /** Which handle is held; "either" until handles that lie together are pulled one way. */
  let held: "start" | "end" | "either" | null = null;
  let from = 0;
  function valueAt(x: number) {
    const box = line.getBoundingClientRect();
    const part = Math.max(0, Math.min(1, (x - box.left - thumb / 2) / (box.width - thumb)));
    return Number(Math.min(max, min + Math.round((part * (top - min)) / step) * step).toFixed(4));
  }
  function down(event: PointerEvent) {
    if (disabled || event.button !== 0) return;
    event.preventDefault();
    line.setPointerCapture(event.pointerId);
    const at = valueAt(event.clientX), reach = (thumb / Math.max(1, line.clientWidth - thumb)) * (top - min);
    from = event.clientX;
    if (end - start < reach / 2 && Math.abs(at - start) < reach / 2) held = "either";
    else held = Math.abs(at - start) < Math.abs(at - end) || (at < start) ? "start" : "end";
    if (held !== "either") move(at);
  }
  function drag(event: PointerEvent) {
    if (!held) return;
    if (held === "either") {
      if (Math.abs(event.clientX - from) < 3) return;
      held = event.clientX < from ? "start" : "end";
    }
    move(valueAt(event.clientX));
  }
  function move(to: number) {
    line.querySelectorAll("input")[held === "start" ? 0 : 1].focus({ preventScroll: true });
    if (held === "start") onstart(to);
    else onend(to);
  }
</script>

<div class="range-field" class:disabled>
  <!-- svelte-ignore a11y_no_static_element_interactions: the two inputs in it take the keyboard -->
  <div class="range-track" bind:this={line} onpointerdown={down} onpointermove={drag} onpointerup={() => (held = null)} onpointercancel={() => (held = null)}>
    <span class="range-fill" aria-hidden="true" style:left={`calc(${thumb / 2}px + (100% - ${thumb}px) * ${percent(start) / 100})`} style:right={`calc(${thumb / 2}px + (100% - ${thumb}px) * ${1 - percent(end) / 100})`}></span>
    <input type="range" {min} max={top} {step} value={shown(start)} {disabled} aria-label={startLabel} aria-valuetext={format(start)} oninput={(e) => onstart(Math.min(max, e.currentTarget.valueAsNumber))} onkeydown={(e) => onkey?.(e, start, onstart)} />
    <input type="range" {min} max={top} {step} value={shown(end)} {disabled} aria-label={endLabel} aria-valuetext={format(end)} oninput={(e) => onend(Math.min(max, e.currentTarget.valueAsNumber))} onkeydown={(e) => onkey?.(e, end, onend)} />
  </div>
  <div class="range-values"><span>{format(start)}</span><span>{format(end)}</span></div>
</div>
