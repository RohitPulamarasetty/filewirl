<!--
  Start and end on one track. Two native range inputs, each reachable and
  adjustable from the keyboard; the parent keeps them from crossing.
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
  const percent = (n: number) => (max > min ? ((n - min) / (max - min)) * 100 : 0);
</script>

<div class="range-field" class:disabled>
  <div class="range-track">
    <span class="range-fill" aria-hidden="true" style:left={`${percent(start)}%`} style:right={`${100 - percent(end)}%`}></span>
    <input type="range" {min} {max} {step} value={start} {disabled} aria-label={startLabel} aria-valuetext={format(start)} oninput={(e) => onstart(e.currentTarget.valueAsNumber)} onkeydown={(e) => onkey?.(e, start, onstart)} />
    <input type="range" {min} {max} {step} value={end} {disabled} aria-label={endLabel} aria-valuetext={format(end)} oninput={(e) => onend(e.currentTarget.valueAsNumber)} onkeydown={(e) => onkey?.(e, end, onend)} />
  </div>
  <div class="range-values"><span>{format(start)}</span><span>{format(end)}</span></div>
</div>
