<!--
  A size with its unit. `value` is always in the base unit (the first unit's
  factor is usually 1); changing the unit changes only how it is shown.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import Field from "./Field.svelte";
  let {
    label,
    value = $bindable(),
    units,
    min,
    max,
    help = "",
    disabled = false,
    unit = $bindable(),
  }: {
    label: string;
    value?: any;
    units: { id: string; factor: number }[];
    /** Limits in the base unit. */
    min: number;
    max: number;
    help?: string;
    disabled?: boolean;
    /** The unit someone chose; bind it where the field can leave the page and come back. */
    unit?: string;
  } = $props();
  const id = $props.id();
  const trim = (n: number) => Number(n.toFixed(6));
  // The largest unit the starting value is at least one of.
  const usual = untrack(() => ([...units].reverse().find((u) => Number(value) >= u.factor) ?? units[0]).id);
  const shownUnit = $derived(units.find((u) => u.id === unit) ?? units.find((u) => u.id === usual)!);
  const factor = $derived(shownUnit.factor);
  const shown = () => (typeof value === "number" && Number.isFinite(value) ? trim(value / factor) : null);
  const set = (next: number | null) => (value = next === null ? null : trim(next * factor));
  const error = $derived(
    typeof value === "number" && value >= min && value <= max
      ? ""
      : `Use ${trim(min / factor)} to ${trim(max / factor).toLocaleString("en-US")} ${shownUnit.id}.`,
  );
</script>

<Field {label} for={id} {help} {error} inline {disabled} noteId={`${id}-note`}>
  <span class="size-field">
    <input {id} type="number" inputmode="decimal" min={trim(min / factor)} max={trim(max / factor)} step="any" {disabled} bind:value={shown, set} aria-invalid={!!error} aria-describedby={error || help ? `${id}-note` : undefined} />
    <span class="segmented units" role="radiogroup" aria-label={`${label} unit`}>
      {#each units as option (option.id)}
        <label><input type="radio" name={id} checked={shownUnit.id === option.id} {disabled} onchange={() => (unit = option.id)} />{option.id}</label>
      {/each}
    </span>
  </span>
</Field>
