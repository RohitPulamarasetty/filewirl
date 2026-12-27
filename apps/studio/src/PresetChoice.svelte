<script lang="ts">
  import SliderField from "./SliderField.svelte";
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
      <SliderField {label} {min} {max} {unit} bind:value={() => value, set} />
    </div>
  {/if}
</div>

<style>
  .preset-choice { margin-block: 14px; }
  .preset-label { display: block; font-weight: 600; margin-bottom: 6px; }
  .preset-exact { margin-block: 10px; }
  /* The group above already shows the name. */
  .preset-exact :global(.slider-label) { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
