<!-- One choice from a few named presets that each deserve a line of explanation. -->
<script lang="ts">
  import Field from "./Field.svelte";
  type Value = string | number | boolean;
  let {
    label,
    value = $bindable(),
    options,
    help = "",
    disabled = false,
    hideLabel = false,
    onchange,
  }: {
    label: string;
    value?: any;
    options: { value: Value; label: string; note?: string }[];
    help?: string;
    disabled?: boolean;
    hideLabel?: boolean;
    onchange?: (value: any) => void;
  } = $props();
  const id = $props.id();
  function choose(next: Value) {
    value = next;
    onchange?.(next);
  }
</script>

<Field {label} {help} {hideLabel} {disabled} noteId={`${id}-note`}>
  <div class="preset-cards" role="radiogroup" aria-label={label} data-value={value}>
    {#each options as option (option.value)}
      <label class="preset-card" data-value={option.value}>
        <input type="radio" name={id} checked={value === option.value} {disabled} onchange={() => choose(option.value)} />
        <span><strong>{option.label}</strong>{#if option.note}<small>{option.note}</small>{/if}</span>
      </label>
    {/each}
  </div>
</Field>
