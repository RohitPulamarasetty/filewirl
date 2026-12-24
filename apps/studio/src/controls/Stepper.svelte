<!--
  An exact number with − and + buttons, its unit, and a reset to the default.
  A typed value is never rounded or clamped behind the person's back: an
  impossible one is kept, explained, and left for the page to refuse.
-->
<script lang="ts">
  import MarkIcon from "../MarkIcon.svelte";
  import Field from "./Field.svelte";
  import { numberProblem, stepValue } from "./number";
  let {
    label,
    value = $bindable(),
    min,
    max,
    step = 1,
    unit = "",
    defaultValue,
    emptyValue,
    placeholder = "",
    help = "",
    disabled = false,
    disabledReason = "",
    compact = false,
    onchange,
    onfocus,
  }: {
    label: string;
    value?: any;
    min: number;
    max: number;
    step?: number;
    unit?: string;
    defaultValue?: number;
    /** The value an empty box stands for, such as 0 for "Auto". */
    emptyValue?: number;
    placeholder?: string;
    help?: string;
    disabled?: boolean;
    disabledReason?: string;
    /** Label above the box, for two or four fields side by side. */
    compact?: boolean;
    onchange?: () => void;
    onfocus?: () => void;
  } = $props();
  const id = $props.id();
  const off = $derived(disabled || !!disabledReason);
  const shown = () => (emptyValue !== undefined && value === emptyValue ? null : value);
  const set = (next: number | null) => (value = next ?? emptyValue ?? null);
  const error = $derived(off || shown() === null && emptyValue !== undefined ? "" : numberProblem(value, min, max, step, unit));
  function nudge(by: number) {
    value = stepValue(value, by, min, max, step);
    onchange?.();
  }
</script>

<Field {label} for={id} {help} reason={disabledReason} {error} inline={!compact} disabled={off} noteId={`${id}-note`}>
  <span class="stepper">
    {#if defaultValue !== undefined && value !== defaultValue && !off}
      <button type="button" class="field-reset" aria-label={`Reset ${label} to ${defaultValue}${unit ? ` ${unit}` : ""}`} title="Reset to default" onclick={() => { value = defaultValue; onchange?.(); }}><MarkIcon kind="turn-left" size={15} /></button>
    {/if}
    <span class="stepper-box" class:invalid={!!error}>
      <!-- Pointer shortcuts only: the arrow keys do the same in the box itself. -->
      <button type="button" tabindex="-1" aria-hidden="true" disabled={off || Number(value) <= min} onclick={() => nudge(-1)}>−</button>
      <input {id} type="number" inputmode="decimal" {min} {max} {step} {placeholder} disabled={off} bind:value={shown, set} aria-invalid={!!error} aria-describedby={error || help || disabledReason ? `${id}-note` : undefined} {onchange} {onfocus} />
      <button type="button" tabindex="-1" aria-hidden="true" disabled={off || Number(value) >= max} onclick={() => nudge(1)}>+</button>
    </span>
    {#if unit}<span class="field-unit" aria-hidden="true">{unit}</span>{/if}
  </span>
</Field>
