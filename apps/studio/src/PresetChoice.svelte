<script lang="ts">
  type Preset = { value: number; label: string; note?: string };

  /**
   * Named choices over one real number the engine receives. Any other value
   * shows as Custom, with the exact control underneath.
   */
  let {
    label,
    value = $bindable(),
    presets,
    min,
    max,
    unit = "",
  }: { label: string; value: number; presets: Preset[]; min: number; max: number; unit?: string } = $props();

  let custom = $state(false);
  const matched = $derived(custom ? undefined : presets.find((p) => p.value === value));
  const group = $props.id();
  /** A preset chosen elsewhere, such as Reset, leaves Custom. */
  let own = false;
  $effect(() => {
    void value;
    if (!own) custom = false;
    own = false;
  });
  function set(next: number) {
    if (!Number.isFinite(next)) return;
    own = true;
    custom = true;
    value = next;
  }
  function pick(next: number) {
    custom = false;
    value = next;
  }
</script>

<div class="preset-choice" role="radiogroup" aria-label={label}>
  <span class="preset-label">{label}</span>
  <div class="segmented">
    {#each presets as preset}
      <label><input type="radio" name={group} checked={matched === preset} onchange={() => pick(preset.value)} />{preset.label}</label>
    {/each}
    <label><input type="radio" name={group} checked={!matched} onchange={() => (custom = true)} />Custom</label>
  </div>
  {#if matched}
    {#if matched.note}<p class="help">{matched.note}</p>{/if}
  {:else}
    <div class="preset-exact">
      <input type="range" aria-label={label} {min} {max} step="1" {value} aria-valuetext={`${value}${unit ? ` ${unit}` : ""}`} oninput={(e) => set(e.currentTarget.valueAsNumber)} />
      <input type="number" aria-label={`Exact ${label.toLowerCase()}`} {min} {max} step="1" {value} oninput={(e) => set(e.currentTarget.valueAsNumber)} />
      {#if unit}<span>{unit}</span>{/if}
    </div>
    {#if value < min || value > max}<p class="error">Use {min} to {max}{unit ? ` ${unit}` : ""}.</p>{/if}
  {/if}
</div>

<style>
  .preset-choice { margin-block: 14px; }
  .preset-label { display: block; font-weight: 600; margin-bottom: 6px; }
  .preset-exact { display: flex; align-items: center; gap: 10px; margin-block: 10px; }
  .preset-exact input[type="range"] { flex: 1; min-width: 0; }
  .preset-exact input[type="number"] { width: 5.5em; padding: 6px; border: 1px solid var(--line); border-radius: 6px; color: var(--ink); background: var(--surface); font: inherit; }
</style>
