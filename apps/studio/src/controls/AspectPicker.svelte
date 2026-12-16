<!-- Shapes shown as shapes: one radio tile for each aspect ratio. -->
<script lang="ts">
  import Field from "./Field.svelte";
  let {
    label,
    value = $bindable(),
    options,
    help = "",
    disabled = false,
    onchange,
  }: {
    label: string;
    value?: string;
    /** `ratio` is null for "keep" or "freeform". */
    options: { value: string; label: string; ratio: [number, number] | null; disabled?: boolean; reason?: string }[];
    help?: string;
    disabled?: boolean;
    onchange?: (value: string) => void;
  } = $props();
  const id = $props.id();
  /** The ratio drawn inside a 28 by 22 box. */
  function frame([w, h]: [number, number]) {
    const scale = Math.min(28 / w, 22 / h);
    const width = w * scale, height = h * scale;
    return { x: (32 - width) / 2, y: (26 - height) / 2, width, height };
  }
  function choose(next: string) {
    value = next;
    onchange?.(next);
  }
</script>

<Field {label} {help} {disabled} noteId={`${id}-note`}>
  <div class="aspect-picker" role="radiogroup" aria-label={label} data-value={value}>
    {#each options as option (option.value)}
      <label data-value={option.value} title={option.disabled ? option.reason : undefined}>
        <input type="radio" name={id} checked={value === option.value} disabled={disabled || option.disabled} onchange={() => choose(option.value)} />
        <svg viewBox="0 0 32 26" width="32" height="26" aria-hidden="true">
          {#if option.ratio}<rect {...frame(option.ratio)} rx="2" />
          {:else}<rect x="5" y="4" width="22" height="18" rx="2" stroke-dasharray="3 2.5" />{/if}
        </svg>
        <span>{option.label}</span>
      </label>
    {/each}
  </div>
</Field>
