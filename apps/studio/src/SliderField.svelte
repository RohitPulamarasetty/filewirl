<script lang="ts">
  import MarkIcon from "./MarkIcon.svelte";
  import { track } from "./controls/track";
  // One slider for every numeric setting: the track for quick changes, a number
  // box for an exact value, the unit, and (when a default is given) a reset.
  // The range and the box share one value, and both keep it between min and max.
  let {
    label,
    value = $bindable(0),
    min,
    max,
    step = 1,
    unit = "",
    defaultValue,
    disabled = false,
    disabledReason = "",
    help = "",
    valuetext,
  }: {
    label: string;
    value?: number;
    min: number;
    max: number;
    step?: number;
    unit?: string;
    defaultValue?: number;
    disabled?: boolean;
    /** Says why it cannot be used; any text here also disables it. */
    disabledReason?: string;
    help?: string;
    /** Spoken value, when the plain number is not enough. */
    valuetext?: (value: number) => string;
  } = $props();
  const id = $props.id();
  let box: HTMLInputElement;
  let invalid = $state(false);
  const off = $derived(disabled || !!disabledReason);
  const decimals = $derived((String(step).split(".")[1] ?? "").length);
  const clamp = (n: number) => Math.min(max, Math.max(min, n));
  const snap = (n: number) => Number(clamp(Math.round((n - min) / step) * step + min).toFixed(decimals));
  function typed(event: Event) {
    const n = (event.currentTarget as HTMLInputElement).valueAsNumber;
    invalid = !Number.isFinite(n) || n < min || n > max;
    // A value in range applies at once; a half-typed one waits for the field to be left.
    if (!invalid) value = n;
  }
  function settle() {
    const n = box.valueAsNumber;
    value = Number.isFinite(n) ? snap(n) : snap(value);
    box.value = String(value);
    invalid = false;
  }
  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      settle();
    }
  }
  const spoken = $derived(valuetext ? valuetext(value) : `${value}${unit ? ` ${unit}` : ""}`);
</script>

<div class="slider-field" class:disabled={off}>
  <label class="slider-label" for={id}>{label}</label>
  <div class="slider-row">
    <input
      {id}
      type="range"
      {min}
      {max}
      {step}
      disabled={off}
      bind:value
      style={track(value, min, max)}
      aria-valuetext={spoken}
      aria-describedby={disabledReason || help ? `${id}-note` : undefined}
    />
    <span class="slider-number" class:invalid>
      <input
        bind:this={box}
        type="number"
        inputmode="decimal"
        aria-label={`${label}, exact value`}
        aria-invalid={invalid}
        {min}
        {max}
        {step}
        disabled={off}
        {value}
        oninput={typed}
        onblur={settle}
        {onkeydown}
      />
      <span class="slider-unit" aria-hidden="true">{unit ?? ""}</span>
    </span>
    {#if defaultValue !== undefined}
      <!-- Always in the layout, so the track keeps its width while it is dragged. -->
      <button type="button" class="slider-reset" class:idle={value === defaultValue || off} aria-label={`Reset ${label} to ${defaultValue}${unit ? ` ${unit}` : ""}`} title="Reset" onclick={() => (value = defaultValue)}><MarkIcon kind="turn-left" size={15} /></button>
    {/if}
  </div>
  {#if disabledReason || help}<p class="field-help" id={`${id}-note`}>{disabledReason || help}</p>{/if}
  {#if invalid}<p class="slider-error" role="status">Use {min} to {max}{unit ? ` ${unit}` : ""}.</p>{/if}
</div>
