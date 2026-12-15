<script lang="ts">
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
    /** Spoken value, when the plain number is not enough. */
    valuetext?: (value: number) => string;
  } = $props();
  const id = $props.id();
  let box: HTMLInputElement;
  let invalid = $state(false);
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

<div class="slider-field" class:disabled>
  <label class="slider-label" for={id}>{label}</label>
  <div class="slider-row">
    <input
      {id}
      type="range"
      {min}
      {max}
      {step}
      {disabled}
      bind:value
      aria-valuetext={spoken}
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
        {disabled}
        {value}
        oninput={typed}
        onblur={settle}
        {onkeydown}
      />
      {#if unit}<span class="slider-unit" aria-hidden="true">{unit}</span>{/if}
    </span>
    {#if defaultValue !== undefined}
      <!-- Always in the layout, so the track keeps its width while it is dragged. -->
      <button type="button" class="slider-reset" class:idle={value === defaultValue || disabled} aria-label={`Reset ${label} to ${defaultValue}${unit ? ` ${unit}` : ""}`} title="Reset" onclick={() => (value = defaultValue)}>↺</button>
    {/if}
  </div>
  {#if invalid}<p class="slider-error" role="status">Use {min} to {max}{unit ? ` ${unit}` : ""}.</p>{/if}
</div>
